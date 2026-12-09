//! NetSqueeze 握手:进配置阶段时发 `netsqueeze:hello_v1`。服务器装了 NetSqueeze 就回 enable 并切到流式压缩,
//! 解压在 vendor/azalea-protocol 的读包层(src/netsqueeze.rs);没装的服务器不理这个包,照走原版。

use azalea::{
    app::{App, Plugin, Update},
    ecs::prelude::*,
    packet::{config::SendConfigPacketEvent, login::InLoginState},
    protocol::packets::config::ServerboundCustomPayload,
};

/// 协议版本,和 NetSqueeze 服务端 `stream/Protocol.VERSION` 对齐
const HELLO: &str = "netsqueeze:hello_v1";

pub struct NetSqueezePlugin;

impl Plugin for NetSqueezePlugin {
    fn build(&self, app: &mut App) {
        app.add_systems(Update, send_hello);
    }
}

/// 离开登录阶段(进入配置阶段)的那一刻发,和原版 mod 发 hello 的时机一样
fn send_hello(mut commands: Commands, mut removed: RemovedComponents<InLoginState>) {
    for entity in removed.read() {
        commands.trigger(SendConfigPacketEvent::new(
            entity,
            ServerboundCustomPayload {
                identifier: HELLO.into(),
                data: Vec::new().into(),
            },
        ));
    }
}
