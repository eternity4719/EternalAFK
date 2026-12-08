//! 永恒挂机改动:NetSqueeze 下行流式压缩(永恒世界服务器的省流插件,协议见 github.com/eternity4719/NetSqueeze)。
//!
//! 客户端进配置阶段时发 `netsqueeze:hello_v1`(不带数据,发包在 eternity-bot 里);服务器认得就先按原版格式发
//! `netsqueeze:enable`,之后发来的字节全是新格式:`varint 帧长 + deflate 输出`,整条连接共用一个 raw deflate 流
//! (nowrap),每帧以 SYNC_FLUSH 结尾;解压后是一串 `varint 包长 + 包字节(包 id + 包体)`,不再有原版的压缩长度前缀。
//! 上行不变。
//!
//! 读包层不知道当前处于哪个阶段,所以一直盯着:原版格式下解出一个"包号 1(配置阶段的 custom_payload)+
//! 频道名 netsqueeze:enable"的包就当场切换。同一批收到的字节里,紧跟在 enable 后面的已经是新格式了,
//! 它们还留在原来的缓冲区里,切换后直接按新格式切帧。

use std::io::Cursor;

use azalea_buf::AzBufVar;
use flate2::{Decompress, FlushDecompress};

use crate::read::{ReadPacketError, frame_splitter};

const ENABLE: &[u8] = b"netsqueeze:enable";
/// 配置阶段 clientbound custom_payload 的包号
const CONFIG_CUSTOM_PAYLOAD: u8 = 0x01;

#[derive(Default)]
pub struct Squeeze {
    stream: Option<Stream>,
}

struct Stream {
    inflate: Decompress,
    /// 解压出来、还没切成包的字节
    out: Vec<u8>,
    pos: usize,
}

impl Squeeze {
    pub fn is_active(&self) -> bool {
        self.stream.is_some()
    }

    /// 原版格式下每解出一个包都看一眼是不是 enable
    pub fn check_enable(&mut self, raw_packet: &[u8]) {
        if self.stream.is_some() {
            return;
        }
        // 包号(一字节 varint)+ 频道名(varint 长度 17 + 字节)
        if raw_packet.len() < 2 + ENABLE.len() || raw_packet[0] != CONFIG_CUSTOM_PAYLOAD {
            return;
        }
        if raw_packet[1] as usize != ENABLE.len() || &raw_packet[2..2 + ENABLE.len()] != ENABLE {
            return;
        }
        tracing::info!("服务器已启用 NetSqueeze 流式压缩");
        self.stream = Some(Stream { inflate: Decompress::new(false), out: Vec::new(), pos: 0 });
    }

    /// 新格式:先从解压缓冲里切包,不够就从原始缓冲里切一帧解压,原始缓冲也不够就返回 None 等更多数据
    pub fn next_packet(&mut self, buffer: &mut Cursor<Vec<u8>>) -> Result<Option<Box<[u8]>>, Box<ReadPacketError>> {
        let stream = self.stream.as_mut().expect("NetSqueeze 还没启用");
        loop {
            if let Some(packet) = stream.pop_packet()? {
                return Ok(Some(packet));
            }
            let Some(frame) = frame_splitter(buffer).map_err(ReadPacketError::from)? else {
                return Ok(None);
            };
            stream.inflate_frame(&frame)?;
        }
    }
}

impl Stream {
    fn pop_packet(&mut self) -> Result<Option<Box<[u8]>>, Box<ReadPacketError>> {
        let rest = &self.out[self.pos..];
        if rest.is_empty() {
            return Ok(None);
        }
        let mut cursor = Cursor::new(rest);
        // varint 没读全(包长跨帧)也当成"还不够"
        let Ok(len) = u32::azalea_read_var(&mut cursor) else { return Ok(None) };
        let header = cursor.position() as usize;
        let len = len as usize;
        if rest.len() < header + len {
            return Ok(None);
        }
        let packet = rest[header..header + len].to_vec().into_boxed_slice();
        self.pos += header + len;
        // 读完的部分收掉,别让缓冲一直涨
        if self.pos == self.out.len() {
            self.out.clear();
            self.pos = 0;
        } else if self.pos > 64 * 1024 {
            self.out.drain(..self.pos);
            self.pos = 0;
        }
        Ok(Some(packet))
    }

    fn inflate_frame(&mut self, frame: &[u8]) -> Result<(), Box<ReadPacketError>> {
        let mut input = frame;
        loop {
            self.out.reserve((input.len() * 4).max(16 * 1024));
            let before = self.inflate.total_in();
            self.inflate
                .decompress_vec(input, &mut self.out, FlushDecompress::Sync)
                .map_err(|e| Box::new(ReadPacketError::from(std::io::Error::other(format!("NetSqueeze 解压失败: {e}")))))?;
            let consumed = (self.inflate.total_in() - before) as usize;
            input = &input[consumed..];
            // 输入吃完、输出也没把缓冲写满,这一帧就解完了;写满了说明还有没吐出来的,扩容接着解
            if input.is_empty() && self.out.len() < self.out.capacity() {
                return Ok(());
            }
        }
    }
}
