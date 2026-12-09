//! 引擎:单独一条线程跑 azalea 的 swarm(所有号共用一个 ECS、共用一份世界数据),界面通过指令通道控制它。
//!
//! 重连用 azalea 自带的按实体重连(`AutoReconnectDelay` 组件),每次掉线换一个区间内的随机延迟;
//! 手动停止时把这个组件摘掉再断开,就不会再连回去。

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
    thread,
    time::{Duration, Instant},
};

use azalea::{
    Client, Event,
    account::Account,
    auto_reconnect::{AutoReconnectDelay, InternalReconnectAfter},
    join::CreateConnectionTask,
    ecs::{entity::Entity, world::World},
    entity::inventory::Inventory,
    inventory::{CloseContainerEvent, ContainerClickEvent, SetSelectedHotbarSlotEvent},
    prelude::*,
    swarm::{Swarm, SwarmBuilder, SwarmEvent},
    world::WorldName,
};
use azalea_inventory::operations::{ClickOperation, PickupClick, QuickMoveClick, ThrowClick};
use parking_lot::{Mutex, RwLock};
use rand::Rng;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tracing::{info, warn};

use crate::{
    config::{AccountConfig, AppConfig, AuthKind},
    features::FeaturesPlugin,
    login::{LoginPlugin, Passwords},
    microsoft,
    netsqueeze::NetSqueezePlugin,
    runtime::BotSettings,
    state::{AccountStats, Shared, SharedPlugin, Status},
};

/// 界面发给引擎的指令
#[derive(Debug)]
pub enum Cmd {
    /// 整份新配置(加号删号、改设置都走这个);改了服务器地址的话,之后上线的号连新地址
    SetConfig(AppConfig),
    Start(String),
    Stop(String),
    StartAll,
    StopAll,
    /// 代发聊天或指令(/ 开头)
    Chat(String, String),
    /// 丢掉背包某一格(整组)
    Drop(String, usize),
    /// 选快捷栏某一格(0~8)
    Select(String, u8),
    /// 点服务器打开的界面里的一格:(号, 界面编号, 格子号, 怎么点)。界面编号对不上(已经换了界面)就不点
    MenuClick(String, i32, u16, MenuButton),
    /// 关掉服务器打开的界面
    MenuClose(String),
    /// 所有号下线、统计落盘、引擎退出;做完了往通道里回一声(用 [`Engine::shutdown`])
    Shutdown(Option<std::sync::mpsc::Sender<()>>),
}

/// 点界面格子的方式,和游戏里一样
#[derive(Clone, Copy, Debug)]
pub enum MenuButton {
    Left,
    Right,
    /// Shift + 左键:整组快速移到另一边
    Shift,
}

pub struct Engine {
    tx: UnboundedSender<Cmd>,
    pub shared: Shared,
}

impl Engine {
    /// 起引擎线程。data_dir 放统计文件
    pub fn start(config: AppConfig, data_dir: PathBuf) -> Self {
        let shared = Shared::default();
        *shared.stats.lock() = load_stats(&data_dir);
        let (tx, rx) = unbounded_channel();
        let state = EngineState {
            rx: Arc::new(Mutex::new(Some(rx))),
            shared: shared.clone(),
            config: Arc::new(RwLock::new(config)),
            passwords: Passwords::default(),
            data_dir,
        };
        for account in &state.config.read().accounts {
            shared.view_mut(&account.name, |_| {});
        }
        thread::Builder::new()
            .name("eternity-engine".into())
            .spawn(move || run(state))
            .expect("起引擎线程失败");
        Self { tx, shared }
    }

    pub fn send(&self, cmd: Cmd) {
        let _ = self.tx.send(cmd);
    }

    /// 退出程序前调:所有号下线、统计落盘,等引擎做完再返回(最多等 timeout,引擎卡住也不会一直等)
    pub fn shutdown(&self, timeout: Duration) {
        let (done, wait) = std::sync::mpsc::channel();
        self.send(Cmd::Shutdown(Some(done)));
        let _ = wait.recv_timeout(timeout);
    }
}

/// azalea 要求 swarm state 能 Default(用不到,引擎显式给)
#[derive(Clone, Resource, Default)]
struct EngineState {
    rx: Arc<Mutex<Option<UnboundedReceiver<Cmd>>>>,
    shared: Shared,
    config: Arc<RwLock<AppConfig>>,
    passwords: Passwords,
    data_dir: PathBuf,
}

fn run(state: EngineState) {
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().expect("起 tokio 失败");
    rt.block_on(async move {
        loop {
            let server = state.config.read().server.clone();
            info!("引擎启动,服务器 {server}");
            let exit = SwarmBuilder::new()
                .add_plugins((
                    SharedPlugin(state.shared.clone()),
                    LoginPlugin { passwords: state.passwords.clone() },
                    NetSqueezePlugin,
                    FeaturesPlugin,
                ))
                .set_handler(handle_bot)
                .set_swarm_handler(handle_swarm)
                .set_swarm_state(state.clone())
                .reconnect_after(None)
                .start(server.as_str())
                .await;
            if state.rx.lock().is_none() && matches!(exit, AppExit::Success) {
                // 正常退出(界面关了)
                save_stats(&state.data_dir, &state.shared.stats.lock());
                return;
            }
            // 地址解析失败之类:过一会儿再起,期间界面上显示连不上
            warn!("引擎退出({exit:?}),10 秒后重试");
            for name in state.config.read().accounts.iter().map(|a| a.name.clone()) {
                state.shared.view_mut(&name, |v| {
                    if v.status != Status::Offline {
                        v.status = Status::Reconnecting;
                        v.status_text = format!("解析不了服务器地址 {server},10 秒后重试");
                    }
                });
            }
            if !wait_retry(&state).await {
                return;
            }
        }
    });
}

/// 引擎没起来(启动时地址解析失败)等着重试的这 10 秒:控制循环还没起,界面发来的指令只能在这里收。
/// 新配置照收,地址改了马上重试;要退出就存好统计退出(返回 false);上线之类的先丢掉(界面上显示着连不上)
async fn wait_retry(state: &EngineState) -> bool {
    let server = state.config.read().server.clone();
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let cmd = state.rx.lock().as_mut().and_then(|rx| rx.try_recv().ok());
        match cmd {
            Some(Cmd::SetConfig(cfg)) => {
                let changed = cfg.server != server;
                *state.config.write() = cfg;
                if changed {
                    return true;
                }
            }
            Some(Cmd::Shutdown(done)) => {
                save_stats(&state.data_dir, &state.shared.stats.lock());
                if let Some(done) = done {
                    let _ = done.send(());
                }
                return false;
            }
            Some(_) => {}
            None => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
    true
}

async fn handle_swarm(swarm: Swarm, event: SwarmEvent, state: EngineState) -> anyhow::Result<()> {
    if let SwarmEvent::Init = event {
        let Some(rx) = state.rx.lock().take() else {
            // 引擎重启:通道还在上一轮的控制循环里,那一轮已经随旧 swarm 结束,这里拿不到就不管了
            return Ok(());
        };
        tokio::task::spawn_local(control_loop(swarm, state, rx));
    }
    Ok(())
}

/// 每个号的事件:上线、掉线、连不上
async fn handle_bot(bot: Client, event: Event, settings: BotSettings) -> anyhow::Result<()> {
    let shared = &settings.shared;
    let name = &settings.name;
    match event {
        Event::Login => {
            shared.view_mut(name, |v| {
                v.status = Status::Online;
                v.status_text.clear();
            });
        }
        Event::Disconnect(reason) => {
            // 没有重连组件 = 自己下的线(点了下线、血少保命、退出):stop_one 已经写好了原因,别记成掉线、别改写
            let Some(delay) = bot.get_component::<AutoReconnectDelay>().map(|d| d.delay) else {
                return Ok(());
            };
            let reason = reason.map(|r| r.to_string()).unwrap_or_else(|| "连接断开".into());
            shared.log(name, "warn", format!("掉线:{reason}"));
            shared.view_mut(name, |v| {
                v.status = Status::Reconnecting;
                v.status_text = format!("{} 秒后重连 · {reason}", delay.as_secs());
            });
            // 下一次换个随机延迟
            let delay = random_delay(&shared_cfg_range(&bot));
            bot.ecs.write().entity_mut(bot.entity).insert(AutoReconnectDelay::new(delay));
        }
        Event::ConnectionFailed(e) => {
            shared.log(name, "warn", format!("连不上服务器:{e}"));
            let reconnect = bot.get_component::<AutoReconnectDelay>().map(|d| d.delay);
            shared.view_mut(name, |v| match reconnect {
                Some(d) => {
                    v.status = Status::Reconnecting;
                    v.status_text = format!("{} 秒后重连 · 连不上服务器:{e}", d.as_secs());
                }
                // 已经点了下线,不会再连
                None => {
                    v.status = Status::Offline;
                    v.status_text = format!("连不上服务器:{e}");
                }
            });
            if reconnect.is_some() {
                let delay = random_delay(&shared_cfg_range(&bot));
                bot.ecs.write().entity_mut(bot.entity).insert(AutoReconnectDelay::new(delay));
            }
        }
        _ => {}
    }
    Ok(())
}

/// 重连延迟区间存在 ECS 资源里(引擎控制循环更新)
#[derive(Clone, Resource)]
struct ReconnectRange(u32, u32);

fn shared_cfg_range(bot: &Client) -> (u32, u32) {
    bot.ecs.read().get_resource::<ReconnectRange>().map(|r| (r.0, r.1)).unwrap_or((10, 30))
}

fn random_delay(range: &(u32, u32)) -> Duration {
    let (lo, hi) = (range.0.min(range.1), range.0.max(range.1).max(1));
    Duration::from_secs(rand::rng().random_range(lo..=hi) as u64)
}

async fn control_loop(swarm: Swarm, state: EngineState, mut rx: UnboundedReceiver<Cmd>) {
    let mut clients: HashMap<String, Client> = HashMap::new();
    // 每个号的配置,改设置时原地替换,运行中的号当场生效
    let mut account_cfgs: HashMap<String, Arc<RwLock<AccountConfig>>> = HashMap::new();
    let mut wanted: HashSet<String> = HashSet::new();
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let mut last_save = Instant::now();
    sync_config(&swarm, &state, &mut account_cfgs);

    if state.config.read().auto_start {
        start_all_enabled(&swarm, &state, &account_cfgs, &mut clients, &mut wanted).await;
    }

    loop {
        tokio::select! {
            cmd = rx.recv() => {
                let Some(cmd) = cmd else { break };
                match cmd {
                    Cmd::SetConfig(cfg) => {
                        let server_changed = cfg.server != state.config.read().server;
                        *state.config.write() = cfg;
                        sync_config(&swarm, &state, &mut account_cfgs);
                        if server_changed {
                            let server = state.config.read().server.clone();
                            match azalea::protocol::address::ResolvableAddr::resolve(server.as_str()).await {
                                Ok(addr) => *swarm.address.write() = addr,
                                Err(e) => warn!("新服务器地址解析失败: {e}"),
                            }
                        }
                    }
                    Cmd::Start(name) => {
                        start_one(&swarm, &state, &account_cfgs, &mut clients, &name).await;
                        wanted.insert(name.to_lowercase());
                    }
                    Cmd::Stop(name) => {
                        stop_one(&state, &mut clients, &name, "已停止");
                        wanted.remove(&name.to_lowercase());
                    }
                    Cmd::StartAll => start_all_enabled(&swarm, &state, &account_cfgs, &mut clients, &mut wanted).await,
                    Cmd::StopAll => {
                        let names: Vec<String> = clients.keys().cloned().collect();
                        for name in names {
                            stop_one(&state, &mut clients, &name, "已停止");
                        }
                        wanted.clear();
                    }
                    Cmd::Chat(name, text) => {
                        if let Some(c) = clients.get(&name.to_lowercase()) {
                            c.chat(text.clone());
                            state.shared.log(&name, "info", format!("你发送了:{text}"));
                        }
                    }
                    Cmd::Drop(name, slot) => {
                        if let Some(c) = clients.get(&name.to_lowercase()) {
                            let mut ecs = c.ecs.write();
                            // 开着别的界面时丢不了自己背包里的(界面编号对不上,azalea 也不发)
                            if in_game(&ecs, c.entity).is_none_or(|inv| inv.id != 0) {
                                continue;
                            }
                            ecs.trigger(ContainerClickEvent {
                                entity: c.entity,
                                window_id: 0,
                                operation: ClickOperation::Throw(ThrowClick::All { slot: slot as u16 }),
                            });
                        }
                    }
                    Cmd::MenuClick(name, window, slot, button) => {
                        if let Some(c) = clients.get(&name.to_lowercase()) {
                            let mut ecs = c.ecs.write();
                            // 界面已经关了或者换了一个,这次点击作废(免得点到新界面的同一格)
                            if in_game(&ecs, c.entity).is_none_or(|inv| inv.id != window || inv.container_menu.is_none()) {
                                continue;
                            }
                            let operation = match button {
                                MenuButton::Left => ClickOperation::Pickup(PickupClick::Left { slot: Some(slot) }),
                                MenuButton::Right => ClickOperation::Pickup(PickupClick::Right { slot: Some(slot) }),
                                MenuButton::Shift => ClickOperation::QuickMove(QuickMoveClick::Left { slot }),
                            };
                            ecs.trigger(ContainerClickEvent { entity: c.entity, window_id: window, operation });
                        }
                    }
                    Cmd::MenuClose(name) => {
                        if let Some(c) = clients.get(&name.to_lowercase()) {
                            let mut ecs = c.ecs.write();
                            let Some(id) = in_game(&ecs, c.entity).filter(|inv| inv.container_menu.is_some()).map(|inv| inv.id) else {
                                continue;
                            };
                            ecs.trigger(CloseContainerEvent { entity: c.entity, id });
                        }
                    }
                    Cmd::Select(name, slot) => {
                        if let Some(c) = clients.get(&name.to_lowercase()) {
                            let mut ecs = c.ecs.write();
                            if in_game(&ecs, c.entity).is_some() {
                                ecs.trigger(SetSelectedHotbarSlotEvent { entity: c.entity, slot: slot.min(8) });
                            }
                        }
                    }
                    Cmd::Shutdown(done) => {
                        let names: Vec<String> = clients.keys().cloned().collect();
                        for name in names {
                            stop_one(&state, &mut clients, &name, "已退出");
                        }
                        save_stats(&state.data_dir, &state.shared.stats.lock());
                        // 等断开的包发出去
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        if let Some(done) = done {
                            let _ = done.send(());
                        }
                        swarm.exit();
                        return;
                    }
                }
            }
            _ = tick.tick() => {
                // ECS 里要求下线的(血太少保命)
                let requests: Vec<(String, String)> = std::mem::take(&mut *state.shared.stop_requests.lock());
                for (name, reason) in requests {
                    state.shared.log(&name, "warn", reason.clone());
                    stop_one(&state, &mut clients, &name, &reason);
                    wanted.remove(&name.to_lowercase());
                }
                if last_save.elapsed() > Duration::from_secs(60) {
                    last_save = Instant::now();
                    save_stats(&state.data_dir, &state.shared.stats.lock());
                }
            }
        }
    }
}

/// 号的背包,前提是号还在游戏里。掉线、换子服(服务器让它重走配置阶段)时背包和世界组件会被摘掉,
/// 而 azalea 处理点背包、切格子、关界面的回调直接 unwrap 这两个组件,不在游戏里还发就会把控制循环崩掉
fn in_game(ecs: &World, entity: Entity) -> Option<&Inventory> {
    ecs.get::<WorldName>(entity)?;
    ecs.get::<Inventory>(entity)
}

/// 启用的号依次上线,每个之间隔几秒(一起冲上去容易被服务器当成攻击)
async fn start_all_enabled(
    swarm: &Swarm,
    state: &EngineState,
    account_cfgs: &HashMap<String, Arc<RwLock<AccountConfig>>>,
    clients: &mut HashMap<String, Client>,
    wanted: &mut HashSet<String>,
) {
    let names: Vec<String> = state.config.read().accounts.iter().filter(|a| a.enabled).map(|a| a.name.clone()).collect();
    let stagger = Duration::from_secs(state.config.read().stagger_secs as u64);
    let mut first = true;
    for name in &names {
        if clients.get(&name.to_lowercase()).is_some_and(|c| c.logged_in()) {
            continue;
        }
        if !first {
            tokio::time::sleep(stagger).await;
        }
        first = false;
        start_one(swarm, state, account_cfgs, clients, name).await;
        wanted.insert(name.to_lowercase());
    }
}

/// 新配置同步进 ECS:每个号的设置原地替换、密码表、重连区间
fn sync_config(swarm: &Swarm, state: &EngineState, account_cfgs: &mut HashMap<String, Arc<RwLock<AccountConfig>>>) {
    let cfg = state.config.read();
    {
        let mut passwords = state.passwords.0.write();
        passwords.clear();
        // 没填密码的号不进表:不然遇到 AuthMe 会拿空密码去登,默认密码错就踢,反复被踢还可能连 IP 一起封
        for a in cfg.accounts.iter().filter(|a| !a.password.is_empty()) {
            passwords.insert(a.name.to_lowercase(), a.password.clone());
        }
    }
    for a in &cfg.accounts {
        let key = a.name.to_lowercase();
        match account_cfgs.get(&key) {
            Some(existing) => *existing.write() = a.clone(),
            None => {
                account_cfgs.insert(key, Arc::new(RwLock::new(a.clone())));
            }
        }
        state.shared.view_mut(&a.name, |v| v.name = a.name.clone());
    }
    // 删掉的号从界面列表里去掉
    let keep: HashSet<String> = cfg.accounts.iter().map(|a| a.name.to_lowercase()).collect();
    state.shared.views.write().retain(|k, _| keep.contains(k));
    swarm.ecs.write().insert_resource(ReconnectRange(cfg.reconnect_min_secs, cfg.reconnect_max_secs));
}

async fn start_one(
    swarm: &Swarm,
    state: &EngineState,
    account_cfgs: &HashMap<String, Arc<RwLock<AccountConfig>>>,
    clients: &mut HashMap<String, Client>,
    name: &str,
) {
    let key = name.to_lowercase();
    let Some(cfg) = account_cfgs.get(&key).cloned() else {
        warn!("没有这个号的配置: {name}");
        return;
    };
    let (real_name, auth) = {
        let c = cfg.read();
        (c.name.clone(), c.auth)
    };
    if clients.get(&key).is_some_and(|c| c.logged_in()) {
        return;
    }
    state.shared.view_mut(&real_name, |v| {
        v.status = Status::Connecting;
        v.status_text = if auth == AuthKind::Microsoft { "正在验证微软账号".into() } else { "正在连接".into() };
    });
    let account = match auth {
        AuthKind::Offline => Account::offline(&real_name),
        AuthKind::Microsoft => match microsoft::account(&real_name, &state.data_dir).await {
            Ok(a) => a,
            Err(e) => {
                state.shared.log(&real_name, "warn", e.clone());
                state.shared.view_mut(&real_name, |v| {
                    v.status = Status::Offline;
                    v.status_text = e;
                });
                return;
            }
        },
    };
    state.shared.log(&real_name, "info", "开始连接服务器");
    let settings = BotSettings { name: real_name.clone(), cfg, shared: state.shared.clone() };
    let client = swarm.add(&account, settings).await;
    let range = (state.config.read().reconnect_min_secs, state.config.read().reconnect_max_secs);
    client.ecs.write().entity_mut(client.entity).insert(AutoReconnectDelay::new(random_delay(&range)));
    clients.insert(key, client);
}

fn stop_one(state: &EngineState, clients: &mut HashMap<String, Client>, name: &str, reason: &str) {
    let key = name.to_lowercase();
    let Some(client) = clients.get(&key) else { return };
    {
        let mut ecs = client.ecs.write();
        if let Ok(mut e) = ecs.get_entity_mut(client.entity) {
            e.remove::<AutoReconnectDelay>();
            e.remove::<InternalReconnectAfter>();
            // 还在连(TCP 没建好)时 disconnect 管不到,得把连接任务也掐掉,不然连上了照样登进去
            e.remove::<CreateConnectionTask>();
        }
    }
    client.disconnect();
    let display = state.config.read().accounts.iter().find(|a| a.name.eq_ignore_ascii_case(name)).map(|a| a.name.clone()).unwrap_or(name.to_owned());
    state.shared.view_mut(&display, |v| {
        v.status = Status::Offline;
        v.status_text = reason.to_owned();
        v.activity.clear();
    });
}

fn stats_path(dir: &std::path::Path) -> PathBuf {
    dir.join("stats.json")
}

fn load_stats(dir: &std::path::Path) -> BTreeMap<String, AccountStats> {
    std::fs::read_to_string(stats_path(dir)).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()
}

fn save_stats(dir: &std::path::Path, stats: &BTreeMap<String, AccountStats>) {
    let Ok(json) = serde_json::to_string_pretty(stats) else { return };
    let _ = std::fs::create_dir_all(dir);
    let tmp = stats_path(dir).with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, stats_path(dir));
    }
}
