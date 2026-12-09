//! 引擎:每个服务器一条线程跑一个 azalea 的 swarm(同一个服务器的号共用一个 ECS、共用一份世界数据),
//! 界面发来的指令经 [`Engine`] 按号分到它所在服务器的那一组。
//!
//! 不同服务器必须分开跑:azalea 的世界数据按维度名(minecraft:overworld)共用,两个服的号放一个 swarm,
//! 区块、实体会串到一起(后进服的号直接拿前一个服的区块用,看到别的服的怪)。
//!
//! 重连用 azalea 自带的按实体重连(`AutoReconnectDelay` 组件),每次掉线换一个区间内的随机延迟;
//! 手动停止时把这个组件摘掉再断开,就不会再连回去。

use std::{
    collections::{BTreeMap, HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{Arc, atomic::Ordering},
    thread,
    time::{Duration, Instant},
};

use azalea::{
    Client, Event,
    account::Account,
    auto_reconnect::{AutoReconnectDelay, InternalReconnectAfter},
    ecs::{entity::Entity, world::World},
    entity::{LookDirection, inventory::Inventory},
    inventory::{CloseContainerEvent, ContainerClickEvent, SetSelectedHotbarSlotEvent},
    join::CreateConnectionTask,
    prelude::*,
    swarm::{Swarm, SwarmBuilder, SwarmEvent},
    world::WorldName,
};
use azalea_inventory::operations::{ClickOperation, PickupClick, QuickMoveClick, ThrowClick};
use parking_lot::{Mutex, RwLock};
use rand::Rng;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use tracing::{error, info, warn};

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
    /// 整份新配置(加号删号、改设置都走这个);改了号的服务器地址的话,之后上线连新地址,已经挂着的不受影响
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
    /// 转视角:(号, 水平角, 俯仰角),和原版一样:水平 0 朝南、90 朝西、180 朝北、-90 朝东,俯仰正数低头
    Look(String, f32, f32),
    /// 点服务器打开的界面里的一格:(号, 界面编号, 格子号, 怎么点)。界面编号对不上(已经换了界面)就不点
    MenuClick(String, i32, u16, MenuButton),
    /// 关掉服务器打开的界面
    MenuClose(String),
    /// 所有号下线、统计落盘、引擎退出;要等它做完用 [`Engine::shutdown`]
    Shutdown(Option<std::sync::mpsc::Sender<()>>),
    /// 引擎内部用:「全部上线」按服务器拆开后,让一组把这些号排队上线
    #[doc(hidden)]
    Queue(Vec<String>),
}

impl Cmd {
    /// 只管一个号的指令,是哪个号
    fn account(&self) -> Option<&str> {
        match self {
            Cmd::Start(n)
            | Cmd::Stop(n)
            | Cmd::Chat(n, _)
            | Cmd::Drop(n, _)
            | Cmd::Select(n, _)
            | Cmd::Look(n, ..)
            | Cmd::MenuClick(n, ..)
            | Cmd::MenuClose(n) => Some(n),
            _ => None,
        }
    }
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
    pub shared: Shared,
    router: Mutex<Router>,
    data_dir: PathBuf,
}

impl Engine {
    /// 准备好引擎。线程按需起:哪个服务器有号上线,才起连那个服务器的一组。data_dir 放统计文件
    pub fn start(config: AppConfig, data_dir: PathBuf) -> Self {
        let shared = Shared::default();
        *shared.stats.lock() = load_stats(&data_dir);
        for account in &config.accounts {
            shared.view_mut(&account.name, |_| {});
        }
        let auto_start = config.auto_start;
        let engine = Self {
            router: Mutex::new(Router {
                config,
                data_dir: data_dir.clone(),
                shared: shared.clone(),
                groups: HashMap::new(),
                placed: HashMap::new(),
                closed: false,
            }),
            shared,
            data_dir,
        };
        if auto_start {
            engine.send(Cmd::StartAll);
        }
        engine
    }

    pub fn send(&self, cmd: Cmd) {
        self.router.lock().route(cmd);
    }

    /// 退出程序前调:所有号下线、统计落盘,等各组做完再返回(最多等 timeout,引擎卡住也不会一直等)
    pub fn shutdown(&self, timeout: Duration) {
        let waits = self.router.lock().close();
        let deadline = Instant::now() + timeout;
        for wait in waits {
            let _ = wait.recv_timeout(deadline.saturating_duration_since(Instant::now()));
        }
        save_stats(&self.data_dir, &self.shared.stats.lock());
    }
}

/// 把指令分到各服务器那一组
struct Router {
    config: AppConfig,
    data_dir: PathBuf,
    shared: Shared,
    /// 服务器(小写)→ 连这个服务器的那一组
    groups: HashMap<String, UnboundedSender<Cmd>>,
    /// 号(小写)→ 上一次在哪一组上的线。改了号的服务器后,还挂着的号留在原来那组,下线之前的操作都发到那边
    placed: HashMap<String, String>,
    closed: bool,
}

impl Router {
    fn route(&mut self, cmd: Cmd) {
        if self.closed {
            return;
        }
        match cmd {
            Cmd::SetConfig(cfg) => self.set_config(cfg),
            Cmd::Start(name) => {
                if let Some(key) = self.start_target(&name) {
                    self.send_to(&key, Cmd::Start(name));
                }
            }
            Cmd::StartAll => {
                let names: Vec<String> = self.config.accounts.iter().filter(|a| a.enabled).map(|a| a.name.clone()).collect();
                let mut by_group: BTreeMap<String, Vec<String>> = BTreeMap::new();
                for name in names {
                    if let Some(key) = self.start_target(&name) {
                        by_group.entry(key).or_default().push(name);
                    }
                }
                for (key, names) in by_group {
                    self.send_to(&key, Cmd::Queue(names));
                }
            }
            Cmd::StopAll => {
                for tx in self.groups.values() {
                    let _ = tx.send(Cmd::StopAll);
                }
            }
            Cmd::Shutdown(done) => {
                // 不等:各组下线完自己存统计;一个号都没上过线时没有组,这里先存一份
                save_stats(&self.data_dir, &self.shared.stats.lock());
                let waits = self.close();
                if let Some(done) = done {
                    thread::spawn(move || {
                        for wait in waits {
                            let _ = wait.recv_timeout(Duration::from_secs(5));
                        }
                        let _ = done.send(());
                    });
                }
            }
            Cmd::Queue(_) => {}
            cmd => {
                let Some(lower) = cmd.account().map(str::to_lowercase) else {
                    return;
                };
                let key = self.placed.get(&lower).cloned().or_else(|| self.config_key(&lower));
                if let Some(tx) = key.and_then(|k| self.groups.get(&k)) {
                    let _ = tx.send(cmd);
                }
            }
        }
    }

    /// 号在设置里连哪个服务器(小写);设置里没有这个号就是 None
    fn config_key(&self, name: &str) -> Option<String> {
        let a = self.config.accounts.iter().find(|a| a.name.eq_ignore_ascii_case(name))?;
        Some(self.config.server_key_of(a))
    }

    /// 上线发到哪一组:平常是设置里的服务器;改了服务器、号还挂在原来的服上,就还发给原来那组(那边看它在线,不会重复上)
    fn start_target(&mut self, name: &str) -> Option<String> {
        let lower = name.to_lowercase();
        let key = self.config_key(&lower)?;
        if let Some(old) = self.placed.get(&lower)
            && *old != key
            && self.groups.contains_key(old)
            && self.shared.views.read().get(&lower).is_some_and(|v| v.status != Status::Offline)
        {
            return Some(old.clone());
        }
        self.placed.insert(lower, key.clone());
        Some(key)
    }

    fn set_config(&mut self, cfg: AppConfig) {
        for a in &cfg.accounts {
            self.shared.view_mut(&a.name, |v| v.name = a.name.clone());
        }
        // 删掉的号从界面列表里去掉
        let keep: HashSet<String> = cfg.accounts.iter().map(|a| a.name.to_lowercase()).collect();
        self.shared.views.write().retain(|k, _| keep.contains(k));
        self.placed.retain(|k, _| keep.contains(k));
        self.config = cfg;
        for tx in self.groups.values() {
            let _ = tx.send(Cmd::SetConfig(self.config.clone()));
        }
    }

    /// 发给某一组;这一组还没起(或者线程没了)就起一个
    fn send_to(&mut self, key: &str, cmd: Cmd) {
        let cmd = match self.groups.get(key) {
            Some(tx) => match tx.send(cmd) {
                Ok(()) => return,
                Err(e) => e.0,
            },
            None => cmd,
        };
        let tx = self.spawn_group(key);
        let _ = tx.send(cmd);
        self.groups.insert(key.to_owned(), tx);
    }

    /// 所有组下线退出;返回等各组做完的通道
    fn close(&mut self) -> Vec<std::sync::mpsc::Receiver<()>> {
        self.closed = true;
        self.groups
            .drain()
            .filter_map(|(_, tx)| {
                let (done, wait) = std::sync::mpsc::channel();
                tx.send(Cmd::Shutdown(Some(done))).ok().map(|_| wait)
            })
            .collect()
    }

    fn spawn_group(&self, key: &str) -> UnboundedSender<Cmd> {
        // 地址照设置里写的原样连(大小写只是分组用)
        let server = self
            .config
            .accounts
            .iter()
            .find(|a| self.config.server_key_of(a) == key)
            .map(|a| self.config.server_of(a).to_owned())
            .unwrap_or_else(|| key.to_owned());
        let (tx, rx) = unbounded_channel();
        let state = EngineState {
            rx: Arc::new(Mutex::new(Some(rx))),
            shared: self.shared.clone(),
            config: Arc::new(RwLock::new(self.config.clone())),
            passwords: Passwords::default(),
            data_dir: self.data_dir.clone(),
            server,
            key: key.to_owned(),
            pending: Arc::default(),
        };
        thread::Builder::new()
            .name(format!("eternity-engine {key}"))
            .spawn(move || {
                let group = state.clone();
                // 引擎里哪里 panic 了,线程就没了、这一组的号再也不会动。至少把界面上的号标成离线并说明,
                // 别一直显示「连接中」;再点上线会起一组新的
                if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| run(state))).is_err() {
                    error!("连 {} 的挂机引擎崩了", group.server);
                    for name in group.my_accounts() {
                        group.shared.view_mut(&name, |v| {
                            v.status = Status::Offline;
                            v.status_text = "挂机引擎出错了,请重新上线;总出错就把数据目录里的 log.txt 发给作者".into();
                        });
                    }
                }
            })
            .expect("起引擎线程失败");
        tx
    }
}

/// 一组(一个服务器)的共享状态。azalea 要求 swarm state 能 Default(用不到,引擎显式给)
#[derive(Clone, Resource, Default)]
struct EngineState {
    rx: Arc<Mutex<Option<UnboundedReceiver<Cmd>>>>,
    shared: Shared,
    /// 整份配置;这一组只管连自己服务器的号
    config: Arc<RwLock<AppConfig>>,
    passwords: Passwords,
    data_dir: PathBuf,
    /// 这一组连的服务器地址
    server: String,
    /// 分组用的服务器地址(小写)
    key: String,
    /// 服务器地址解析不了、swarm 还没起来时收到的上线指令,起来后接着办
    pending: Arc<Mutex<Vec<Cmd>>>,
}

impl EngineState {
    /// 设置里连这个服务器的号
    fn my_accounts(&self) -> Vec<String> {
        let cfg = self.config.read();
        cfg.accounts
            .iter()
            .filter(|a| cfg.server_key_of(a) == self.key)
            .map(|a| a.name.clone())
            .collect()
    }
}

fn run(state: EngineState) {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("起 tokio 失败");
    rt.block_on(async move {
        loop {
            let server = state.server.clone();
            info!("引擎启动,服务器 {server}");
            let exit = SwarmBuilder::new()
                .add_plugins((
                    SharedPlugin(state.shared.clone()),
                    LoginPlugin {
                        passwords: state.passwords.clone(),
                    },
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
            let text = format!("解析不了服务器地址 {server},10 秒后重试");
            for name in state.my_accounts() {
                state.shared.view_mut(&name, |v| {
                    if v.status != Status::Offline {
                        v.status = Status::Reconnecting;
                        v.status_text = text.clone();
                    }
                });
            }
            if !wait_retry(&state).await {
                return;
            }
        }
    });
}

/// 引擎没起来(地址解析失败)等着重试的这 10 秒:控制循环还没起,界面发来的指令只能在这里收。
/// 新配置照收;上线的记下来等起来了再办,期间界面上显示连不上;要退出就存好统计退出(返回 false)。
/// 没有要上线的号、设置里也没有号连这个服务器了(地址填错又改了),这一组就不再试了,也返回 false
async fn wait_retry(state: &EngineState) -> bool {
    let text = format!("解析不了服务器地址 {},10 秒后重试", state.server);
    let mark = |name: &str| {
        state.shared.view_mut(name, |v| {
            v.status = Status::Reconnecting;
            v.status_text = text.clone();
        })
    };
    let deadline = Instant::now() + Duration::from_secs(10);
    while Instant::now() < deadline {
        let cmd = state.rx.lock().as_mut().and_then(|rx| rx.try_recv().ok());
        match cmd {
            Some(Cmd::SetConfig(cfg)) => *state.config.write() = cfg,
            Some(Cmd::Shutdown(done)) => {
                save_stats(&state.data_dir, &state.shared.stats.lock());
                if let Some(done) = done {
                    let _ = done.send(());
                }
                return false;
            }
            Some(Cmd::Start(name)) => {
                mark(&name);
                state.pending.lock().push(Cmd::Start(name));
            }
            Some(Cmd::Queue(names)) => {
                for name in &names {
                    mark(name);
                }
                state.pending.lock().push(Cmd::Queue(names));
            }
            Some(Cmd::Stop(name)) => cancel_pending(state, Some(&name)),
            Some(Cmd::StopAll) => cancel_pending(state, None),
            Some(_) => {}
            None => tokio::time::sleep(Duration::from_millis(200)).await,
        }
    }
    !state.pending.lock().is_empty() || !state.my_accounts().is_empty()
}

/// 还没连上就点了下线:把记下的上线指令划掉(None = 全部)
fn cancel_pending(state: &EngineState, name: Option<&str>) {
    let hit = |n: &String| name.is_none_or(|x| x.eq_ignore_ascii_case(n));
    let mut stopped = Vec::new();
    let mut pending = state.pending.lock();
    for cmd in pending.iter_mut() {
        match cmd {
            Cmd::Start(n) if hit(n) => stopped.push(std::mem::take(n)),
            Cmd::Queue(names) => names.retain(|n| {
                let keep = !hit(n);
                if !keep {
                    stopped.push(n.clone());
                }
                keep
            }),
            _ => {}
        }
    }
    pending.retain(|cmd| match cmd {
        Cmd::Start(n) => !n.is_empty(),
        Cmd::Queue(names) => !names.is_empty(),
        _ => true,
    });
    drop(pending);
    for name in stopped {
        state.shared.view_mut(&name, |v| {
            v.status = Status::Offline;
            v.status_text = "已停止".into();
        });
    }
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
    bot.ecs
        .read()
        .get_resource::<ReconnectRange>()
        .map(|r| (r.0, r.1))
        .unwrap_or((10, 30))
}

fn random_delay(range: &(u32, u32)) -> Duration {
    let (lo, hi) = (range.0.min(range.1), range.0.max(range.1).max(1));
    Duration::from_secs(rand::rng().random_range(lo..=hi) as u64)
}

/// 控制循环:收界面的指令、轮询要不要下线保命、排队上线、定时存统计
async fn control_loop(swarm: Swarm, state: EngineState, mut rx: UnboundedReceiver<Cmd>) {
    let (auth_tx, mut auth_rx) = unbounded_channel();
    let mut ctl = Control {
        swarm,
        state,
        clients: HashMap::new(),
        account_cfgs: HashMap::new(),
        queue: VecDeque::new(),
        next_start: Instant::now(),
        authing: HashSet::new(),
        auth_tx,
    };
    ctl.sync_config();
    // 地址解析失败那阵子记下的上线
    let pending = std::mem::take(&mut *ctl.state.pending.lock());
    for cmd in pending {
        ctl.handle(cmd).await;
    }
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    let mut last_save = Instant::now();
    loop {
        tokio::select! {
            cmd = rx.recv() => {
                let Some(cmd) = cmd else { break };
                if !ctl.handle(cmd).await {
                    return;
                }
            }
            Some((key, account)) = auth_rx.recv() => ctl.authed(key, account).await,
            _ = tick.tick() => {
                ctl.on_tick().await;
                if last_save.elapsed() > Duration::from_secs(60) {
                    last_save = Instant::now();
                    save_stats(&ctl.state.data_dir, &ctl.state.shared.stats.lock());
                }
            }
        }
    }
}

/// 控制循环手里的东西。循环里不许干等(错开上线、验证微软账号都不在循环里 await),
/// 不然这期间保命下线、退出都得排队
struct Control {
    swarm: Swarm,
    state: EngineState,
    /// 号名小写 → 客户端(上过线的都在,下线了也留着,再上线复用)
    clients: HashMap<String, Client>,
    /// 这一组管的号的配置,改设置时原地替换,运行中的号当场生效
    account_cfgs: HashMap<String, Arc<RwLock<AccountConfig>>>,
    /// 「全部上线」排队的号,到点上一个(一起冲上去容易被服务器当成攻击)
    queue: VecDeque<String>,
    next_start: Instant,
    /// 正在后台验证微软账号的号;验证完还在这里才上线,期间点了下线就作废
    authing: HashSet<String>,
    auth_tx: UnboundedSender<(String, Result<Account, String>)>,
}

impl Control {
    /// 处理一条指令;返回 false 表示引擎退出了
    async fn handle(&mut self, cmd: Cmd) -> bool {
        match cmd {
            Cmd::SetConfig(cfg) => {
                *self.state.config.write() = cfg;
                self.sync_config();
            }
            Cmd::Start(name) => {
                let key = name.to_lowercase();
                self.queue.retain(|k| *k != key);
                self.start(&key).await;
            }
            Cmd::Stop(name) => self.stop(&name, "已停止"),
            Cmd::Queue(names) => self.queue_up(names),
            // 路由那边已经按服务器拆成了 Queue
            Cmd::StartAll => {}
            Cmd::StopAll => self.stop_all("已停止"),
            Cmd::Chat(name, text) => {
                if let Some(c) = self.clients.get(&name.to_lowercase()) {
                    c.chat(text.clone());
                    self.state.shared.log(&name, "info", format!("你发送了:{text}"));
                }
            }
            Cmd::Drop(name, slot) => {
                let Some(c) = self.clients.get(&name.to_lowercase()) else {
                    return true;
                };
                let mut ecs = c.ecs.write();
                // 开着别的界面时丢不了自己背包里的(界面编号对不上,azalea 也不发)
                if in_game(&ecs, c.entity).is_none_or(|inv| inv.id != 0) {
                    return true;
                }
                ecs.trigger(ContainerClickEvent {
                    entity: c.entity,
                    window_id: 0,
                    operation: ClickOperation::Throw(ThrowClick::All { slot: slot as u16 }),
                });
            }
            Cmd::MenuClick(name, window, slot, button) => {
                let Some(c) = self.clients.get(&name.to_lowercase()) else {
                    return true;
                };
                let mut ecs = c.ecs.write();
                // 界面已经关了或者换了一个,这次点击作废(免得点到新界面的同一格)
                if in_game(&ecs, c.entity).is_none_or(|inv| inv.id != window || inv.container_menu.is_none()) {
                    return true;
                }
                let operation = match button {
                    MenuButton::Left => ClickOperation::Pickup(PickupClick::Left { slot: Some(slot) }),
                    MenuButton::Right => ClickOperation::Pickup(PickupClick::Right { slot: Some(slot) }),
                    MenuButton::Shift => ClickOperation::QuickMove(QuickMoveClick::Left { slot }),
                };
                ecs.trigger(ContainerClickEvent {
                    entity: c.entity,
                    window_id: window,
                    operation,
                });
            }
            Cmd::MenuClose(name) => {
                let Some(c) = self.clients.get(&name.to_lowercase()) else {
                    return true;
                };
                let mut ecs = c.ecs.write();
                let Some(id) = in_game(&ecs, c.entity).filter(|inv| inv.container_menu.is_some()).map(|inv| inv.id) else {
                    return true;
                };
                ecs.trigger(CloseContainerEvent { entity: c.entity, id });
            }
            Cmd::Select(name, slot) => {
                let Some(c) = self.clients.get(&name.to_lowercase()) else {
                    return true;
                };
                let mut ecs = c.ecs.write();
                if in_game(&ecs, c.entity).is_some() {
                    ecs.trigger(SetSelectedHotbarSlotEvent {
                        entity: c.entity,
                        slot: slot.min(8),
                    });
                }
            }
            Cmd::Look(name, yaw, pitch) => {
                let Some(c) = self.clients.get(&name.to_lowercase()) else {
                    return true;
                };
                let mut ecs = c.ecs.write();
                if in_game(&ecs, c.entity).is_none() {
                    return true;
                }
                // 改了朝向,azalea 下一 tick 随位置包发给服务器
                if let Some(mut look) = ecs.get_mut::<LookDirection>(c.entity) {
                    *look = LookDirection::new(yaw, pitch);
                }
            }
            Cmd::Shutdown(done) => {
                self.stop_all("已退出");
                save_stats(&self.state.data_dir, &self.state.shared.stats.lock());
                // 等断开的包发出去
                tokio::time::sleep(Duration::from_millis(300)).await;
                if let Some(done) = done {
                    let _ = done.send(());
                }
                self.swarm.exit();
                return false;
            }
        }
        true
    }

    /// 每半秒:ECS 里要求下线的(血太少保命)马上下;改连别的服务器、已经下线的号交出去;排队上线的到点上一个
    async fn on_tick(&mut self) {
        let requests: Vec<(String, String)> = {
            // 别的组的号留给别的组;设置里已经删掉的号直接扔
            let mut all = self.state.shared.stop_requests.lock();
            let cfg = self.state.config.read();
            let (mine, rest): (Vec<_>, Vec<_>) = all
                .drain(..)
                .partition(|(name, _)| self.account_cfgs.contains_key(&name.to_lowercase()));
            *all = rest
                .into_iter()
                .filter(|(name, _)| cfg.accounts.iter().any(|a| a.name.eq_ignore_ascii_case(name)))
                .collect();
            mine
        };
        for (name, reason) in requests {
            self.state.shared.log(&name, "warn", reason.clone());
            self.stop(&name, &reason);
        }
        self.release_moved();
        if Instant::now() < self.next_start {
            return;
        }
        let Some(key) = self.queue.pop_front() else { return };
        self.start(&key).await;
        self.next_start = Instant::now() + Duration::from_secs(self.state.config.read().stagger_secs as u64);
    }

    /// 改连别的服务器的号,在这边挂着时照常管;下线了就交出去(再上线由新服务器那一组管)
    fn release_moved(&mut self) {
        let moved: Vec<String> = {
            let cfg = self.state.config.read();
            self.account_cfgs
                .keys()
                .filter(|k| {
                    cfg.accounts
                        .iter()
                        .find(|a| a.name.eq_ignore_ascii_case(k))
                        .is_some_and(|a| cfg.server_key_of(a) != self.state.key)
                        && !self.busy(k)
                })
                .cloned()
                .collect()
        };
        for key in moved {
            self.retire(&key);
        }
    }

    /// 排队上线(还没在线、没在排的)
    fn queue_up(&mut self, names: Vec<String>) {
        for name in names {
            let key = name.to_lowercase();
            if !self.account_cfgs.contains_key(&key) || self.busy(&key) || self.queue.contains(&key) {
                continue;
            }
            self.state.shared.view_mut(&name, |v| {
                v.status = Status::Connecting;
                v.status_text = "排队等着上线".into();
            });
            self.queue.push_back(key);
        }
    }

    /// 已经在线、在连、在等重连或者在验证微软账号
    fn busy(&self, key: &str) -> bool {
        self.authing.contains(key)
            || self
                .clients
                .get(key)
                .is_some_and(|c| c.get_component::<AutoReconnectDelay>().is_some())
    }

    async fn start(&mut self, key: &str) {
        let Some(cfg) = self.account_cfgs.get(key).cloned() else {
            warn!("没有这个号的配置: {key}");
            return;
        };
        if self.busy(key) {
            return;
        }
        let (name, auth) = {
            let c = cfg.read();
            (c.name.clone(), c.auth)
        };
        if auth == AuthKind::Offline {
            self.connect(key, Account::offline(&name)).await;
            return;
        }
        // 正版号先验证(令牌过期要联网续,最多等 30 秒),放到后台,验证完从 auth_rx 回来
        self.state.shared.view_mut(&name, |v| {
            v.status = Status::Connecting;
            v.status_text = "正在验证微软账号".into();
        });
        self.authing.insert(key.to_owned());
        let (tx, dir, key) = (self.auth_tx.clone(), self.state.data_dir.clone(), key.to_owned());
        tokio::task::spawn_local(async move {
            let account = microsoft::account(&name, &dir).await;
            let _ = tx.send((key, account));
        });
    }

    /// 微软账号验证完了;验证期间点了下线(authing 里已经没有)就作废
    async fn authed(&mut self, key: String, account: Result<Account, String>) {
        if !self.authing.remove(&key) {
            return;
        }
        match account {
            Ok(account) => self.connect(&key, account).await,
            Err(e) => {
                let name = self.display_name(&key);
                self.state.shared.log(&name, "warn", e.clone());
                self.state.shared.view_mut(&name, |v| {
                    v.status = Status::Offline;
                    v.status_text = e;
                });
            }
        }
    }

    async fn connect(&mut self, key: &str, account: Account) {
        let Some(cfg) = self.account_cfgs.get(key).cloned() else { return };
        let name = cfg.read().name.clone();
        self.state.shared.view_mut(&name, |v| {
            v.status = Status::Connecting;
            v.status_text = "正在连接".into();
        });
        self.state
            .shared
            .log(&name, "info", format!("开始连接服务器 {}", self.state.server));
        let settings = BotSettings {
            name,
            cfg,
            shared: self.state.shared.clone(),
            retired: Arc::default(),
        };
        let client = self.swarm.add(&account, settings).await;
        let range = (
            self.state.config.read().reconnect_min_secs,
            self.state.config.read().reconnect_max_secs,
        );
        client
            .ecs
            .write()
            .entity_mut(client.entity)
            .insert(AutoReconnectDelay::new(random_delay(&range)));
        self.clients.insert(key.to_owned(), client);
    }

    fn stop(&mut self, name: &str, reason: &str) {
        let key = name.to_lowercase();
        let queued = self.queue.contains(&key);
        self.queue.retain(|k| *k != key);
        let authing = self.authing.remove(&key);
        let client = self.clients.get(&key);
        if let Some(client) = client {
            disconnect(client);
        }
        if client.is_none() && !queued && !authing {
            return;
        }
        self.state.shared.view_mut(&self.display_name(&key), |v| {
            v.status = Status::Offline;
            v.status_text = reason.to_owned();
            v.activity.clear();
        });
    }

    fn stop_all(&mut self, reason: &str) {
        let keys: HashSet<String> = self
            .clients
            .keys()
            .chain(self.queue.iter())
            .chain(self.authing.iter())
            .cloned()
            .collect();
        for key in keys {
            self.stop(&key, reason);
        }
    }

    /// 号不归这一组管了(删掉了,或者改连别的服务器、已经下线):悄悄断开、忘掉,界面上的状态不动(删掉的号界面上已经没了,
    /// 改服的号由新的那组写);ECS 里留下的旧实体打上标记,别再往界面上写
    fn retire(&mut self, key: &str) {
        self.account_cfgs.remove(key);
        self.queue.retain(|k| k != key);
        self.authing.remove(key);
        let Some(client) = self.clients.remove(key) else { return };
        if let Some(settings) = client.get_component::<BotSettings>() {
            settings.retired.store(true, Ordering::Relaxed);
        }
        disconnect(&client);
    }

    /// 新配置同步进来:这一组管的号(设置里连这个服务器的,加上改了服务器但还挂在这边的)的设置原地替换,
    /// 不归这边管的放掉;密码表、重连区间
    fn sync_config(&mut self) {
        let cfg = self.state.config.read().clone();
        let mine: Vec<&AccountConfig> = cfg
            .accounts
            .iter()
            .filter(|a| cfg.server_key_of(a) == self.state.key || self.busy(&a.name.to_lowercase()))
            .collect();
        {
            let mut passwords = self.state.passwords.0.write();
            passwords.clear();
            // 没填密码的号不进表:不然遇到 AuthMe 会拿空密码去登,默认密码错就踢,反复被踢还可能连 IP 一起封
            for a in mine.iter().filter(|a| !a.password.is_empty()) {
                passwords.insert(a.name.to_lowercase(), a.password.clone());
            }
        }
        for a in &mine {
            let key = a.name.to_lowercase();
            match self.account_cfgs.get(&key) {
                Some(existing) => *existing.write() = (*a).clone(),
                None => {
                    self.account_cfgs.insert(key, Arc::new(RwLock::new((*a).clone())));
                }
            }
        }
        let keep: HashSet<String> = mine.iter().map(|a| a.name.to_lowercase()).collect();
        let gone: Vec<String> = self.account_cfgs.keys().filter(|k| !keep.contains(*k)).cloned().collect();
        for key in gone {
            self.retire(&key);
        }
        self.swarm
            .ecs
            .write()
            .insert_resource(ReconnectRange(cfg.reconnect_min_secs, cfg.reconnect_max_secs));
    }

    /// 配置里的原样大小写(界面按它显示)
    fn display_name(&self, key: &str) -> String {
        self.state
            .config
            .read()
            .accounts
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case(key))
            .map(|a| a.name.clone())
            .unwrap_or(key.to_owned())
    }
}

/// 断开一个号,不再重连
fn disconnect(client: &Client) {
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
}

/// 号的背包,前提是号还在游戏里。掉线、换子服(服务器让它重走配置阶段)时背包和世界组件会被摘掉,
/// 而 azalea 处理点背包、切格子、关界面的回调直接 unwrap 这两个组件,不在游戏里还发就会把控制循环崩掉
fn in_game(ecs: &World, entity: Entity) -> Option<&Inventory> {
    ecs.get::<WorldName>(entity)?;
    ecs.get::<Inventory>(entity)
}

fn stats_path(dir: &std::path::Path) -> PathBuf {
    dir.join("stats.json")
}

fn load_stats(dir: &std::path::Path) -> BTreeMap<String, AccountStats> {
    std::fs::read_to_string(stats_path(dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// 几组各自定时存、退出时都存,同一时间只许一个在写(写的是同一个临时文件)
static SAVING: Mutex<()> = Mutex::new(());

fn save_stats(dir: &std::path::Path, stats: &BTreeMap<String, AccountStats>) {
    let Ok(json) = serde_json::to_string_pretty(stats) else { return };
    let _guard = SAVING.lock();
    let _ = std::fs::create_dir_all(dir);
    let tmp = stats_path(dir).with_extension("json.tmp");
    if std::fs::write(&tmp, json).is_ok() {
        let _ = std::fs::rename(&tmp, stats_path(dir));
    }
}
