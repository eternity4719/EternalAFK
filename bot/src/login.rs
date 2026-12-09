//! 进服这一段:上报和真人一样的客户端设置、应答 AuthMe 的登录对话框、接受行为准则,进游戏后再按聊天提示补一次 /login。

use std::{
    collections::HashMap,
    sync::Arc,
    time::{Duration, Instant},
};

use azalea::{
    ClientInformation,
    app::{App, Plugin, Update},
    chat::SendChatEvent,
    ecs::prelude::*,
    packet::{
        config::{ReceiveConfigPacketEvent, SendConfigPacketEvent},
        game::ReceiveGamePacketEvent,
    },
    protocol::{
        common::{client_information::ParticleStatus, length_prefixed_nbt::LengthPrefixedNbt},
        packets::{
            config::{ClientboundConfigPacket, ServerboundAcceptCodeOfConduct, ServerboundCustomClickAction},
            game::ClientboundGamePacket,
        },
    },
};
use azalea::{account::Account, prelude::bevy_ecs};
use parking_lot::RwLock;
use simdnbt::owned::{BaseNbt, Nbt, NbtCompound, NbtTag};
use tracing::info;

/// 各账号的登录密码,按游戏名小写存;引擎加号时写进来
#[derive(Resource, Clone, Default)]
pub struct Passwords(pub Arc<RwLock<HashMap<String, String>>>);

impl Passwords {
    pub fn get(&self, name: &str) -> Option<String> {
        self.0.read().get(&name.to_lowercase()).cloned()
    }
}

/// 进游戏后上一次发 /login 的时间,防止聊天提示刷屏时反复发
#[derive(Component)]
pub struct LoginSent(pub Instant);

/// 密码表由外面传进来(引擎和插件共用同一份,加号时引擎往里写)
pub struct LoginPlugin {
    pub passwords: Passwords,
}

impl Plugin for LoginPlugin {
    fn build(&self, app: &mut App) {
        app.insert_resource(self.passwords.clone()).add_systems(
            Update,
            (
                // 离开登录阶段时 azalea 才发客户端设置,在那之前换掉
                disguise_client_information,
                answer_config_dialogs,
                answer_game_dialogs,
            ),
        );
    }
}

/// 上报给服务器的客户端设置照真人来:中文、允许出现在服务器列表、视距 10。
/// azalea 默认是英文 + 不出现在列表,和挂机程序的特征一模一样,会被服务器当成挂机客户端只发聊天和钓鱼的包
pub fn real_client_information() -> ClientInformation {
    ClientInformation {
        language: "zh_cn".to_owned(),
        view_distance: 10,
        allows_listing: true,
        particle_status: ParticleStatus::Decreased,
        ..Default::default()
    }
}

/// azalea 每次开始加入服务器(包括掉线重连,复用同一个实体)都插一份默认设置(英文、不出现在列表)。
/// 一变就检查,不是我们的就整份换掉;真正发出去是在离开登录阶段的时候,远在这之后。
/// 只看 Added 不够:重连时组件早就在了,插入算"改动"不算"新加",实测重连后被服务器认成挂机客户端
fn disguise_client_information(mut query: Query<&mut ClientInformation, Changed<ClientInformation>>) {
    let real = real_client_information();
    for mut info in &mut query {
        if info.language != real.language || info.allows_listing != real.allows_listing || info.view_distance != real.view_distance {
            *info = real.clone();
        }
    }
}

/// 配置阶段:AuthMe 弹的登录对话框直接回填密码提交;行为准则直接接受
fn answer_config_dialogs(
    mut commands: Commands,
    mut events: MessageReader<ReceiveConfigPacketEvent>,
    accounts: Query<&Account>,
    passwords: Res<Passwords>,
) {
    for event in events.read() {
        match event.packet.as_ref() {
            ClientboundConfigPacket::ShowDialog(p) => {
                let text = format!("{:?}", p.dialog);
                let Ok(account) = accounts.get(event.entity) else { continue };
                let name = account.username().to_owned();
                if !text.contains("prejoin-login/submit") {
                    info!("[{name}] 收到不认识的对话框,不处理");
                    continue;
                }
                let Some(password) = passwords.get(&name) else {
                    info!("[{name}] 服务器要求登录,但没填密码");
                    continue;
                };
                info!("[{name}] 回填 AuthMe 登录对话框");
                commands.trigger(SendConfigPacketEvent::new(
                    event.entity,
                    ServerboundCustomClickAction {
                        id: "authme:prejoin-login/submit".into(),
                        payload: LengthPrefixedNbt(text_payload("password", &password)),
                    },
                ));
            }
            ClientboundConfigPacket::CodeOfConduct(_) => {
                commands.trigger(SendConfigPacketEvent::new(event.entity, ServerboundAcceptCodeOfConduct));
            }
            _ => {}
        }
    }
}

/// 游戏阶段:没走进服前对话框的服务器,AuthMe 会在游戏里弹"login $(password)"的指令对话框,或者聊天提示 /login。
/// 提示每隔几秒重复一次,同一个号 8 秒内只发一次
fn answer_game_dialogs(
    mut commands: Commands,
    mut events: MessageReader<ReceiveGamePacketEvent>,
    mut chat: MessageWriter<SendChatEvent>,
    accounts: Query<(&Account, Option<&LoginSent>)>,
    passwords: Res<Passwords>,
) {
    for event in events.read() {
        let wants_login = match event.packet.as_ref() {
            ClientboundGamePacket::ShowDialog(p) => format!("{:?}", p.dialog).contains("login $(password)"),
            ClientboundGamePacket::SystemChat(p) => p.content.to_string().contains("/login"),
            _ => false,
        };
        if !wants_login {
            continue;
        }
        let Ok((account, sent)) = accounts.get(event.entity) else {
            continue;
        };
        if sent.is_some_and(|s| s.0.elapsed() < Duration::from_secs(8)) {
            continue;
        }
        let Some(password) = passwords.get(account.username()) else {
            continue;
        };
        chat.write(SendChatEvent {
            entity: event.entity,
            content: format!("/login {password}"),
        });
        commands.entity(event.entity).insert(LoginSent(Instant::now()));
    }
}

/// 对话框提交带的输入框内容:根标签是一个 compound,键是输入框 id
fn text_payload(key: &str, value: &str) -> Nbt {
    let compound = NbtCompound::from_values(vec![(key.into(), NbtTag::String(value.into()))]);
    Nbt::Some(BaseNbt::new("", compound))
}
