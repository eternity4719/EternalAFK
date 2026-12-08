//! 永恒挂机改动:按钮点击包(custom_click_action)的 NBT 前面原版有一个 varint 长度前缀
//! (`ByteBufCodecs.optionalTagCodec(..).apply(ByteBufCodecs.lengthPrefixed(65536))`),
//! azalea 0.16 直接写裸 NBT,服务器解不开、当场踢人。

use std::io::{self, Cursor, Read, Write};

use azalea_buf::{AzBuf, AzBufVar, BufReadError};
use simdnbt::owned::Nbt;

#[derive(Clone, Debug, PartialEq)]
pub struct LengthPrefixedNbt(pub Nbt);

impl AzBuf for LengthPrefixedNbt {
    fn azalea_read(buf: &mut Cursor<&[u8]>) -> Result<Self, BufReadError> {
        let len = u32::azalea_read_var(buf)? as usize;
        let mut data = vec![0; len];
        buf.read_exact(&mut data)?;
        Ok(Self(Nbt::azalea_read(&mut Cursor::new(&data[..]))?))
    }

    fn azalea_write(&self, buf: &mut impl Write) -> io::Result<()> {
        let mut data = Vec::new();
        self.0.azalea_write(&mut data)?;
        (data.len() as u32).azalea_write_var(buf)?;
        buf.write_all(&data)
    }
}
