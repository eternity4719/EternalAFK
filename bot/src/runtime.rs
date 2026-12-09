//! 每个号在 ECS 里挂的组件:配置(界面改了当场生效)、刷怪/钓鱼/吃东西的运行状态。

use std::{
    collections::HashMap,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Instant,
};

use azalea::{ecs::prelude::*, entity::metadata::Health, prelude::bevy_ecs};
use parking_lot::RwLock;

use crate::config::AccountConfig;

/// 每个号的身份和配置,作为 swarm 的 per-bot state 插到实体上
/// azalea 要求 per-bot state 能 Default(用不到,每个号都是引擎显式给的)
#[derive(Component, Clone, Default)]
pub struct BotSettings {
    pub name: String,
    pub cfg: Arc<RwLock<AccountConfig>>,
    /// 事件处理函数只拿得到这个组件,共享数据也挂在这
    pub shared: crate::state::Shared,
    /// 号改连别的服务器了:这边的实体已经断开不用了,别再往界面上写它的状态(新服务器那边在写)
    pub retired: Arc<AtomicBool>,
}

impl BotSettings {
    pub fn cfg(&self) -> parking_lot::RwLockReadGuard<'_, AccountConfig> {
        self.cfg.read()
    }

    pub fn is_retired(&self) -> bool {
        self.retired.load(Ordering::Relaxed)
    }
}

/// 全局游戏刻计数(所有号同一个调度)
#[derive(Resource, Default)]
pub struct TickCount(pub u64);

pub fn count_ticks(mut tick: ResMut<TickCount>) {
    tick.0 += 1;
}

/// 刷怪的运行状态
#[derive(Component, Default)]
pub struct CombatState {
    /// 上一次出手的游戏刻
    pub last_attack: u64,
    /// 每只怪上一次被我们打的游戏刻(受伤无敌时间 10 tick 内优先打别的;死了算我们的击杀)
    pub hits: HashMap<Entity, (u64, String)>,
    /// 最近一分钟的击杀时刻,算每分钟击杀
    pub recent_kills: Vec<Instant>,
    /// 上一次真打到怪的时间(连续没打到就执行回点指令)
    pub last_hit_at: Option<Instant>,
    pub idle_fired: bool,
    /// 当前在打的怪(界面显示)
    pub target_name: String,
    /// 每只怪上一次算出来的攻击距离(游戏刻, 距离),看它是不是在远离
    pub prev_reach: HashMap<Entity, (u64, f64)>,
    /// 最近几 tick 打过的位置(剑横扫会击退旁边的怪)
    pub recent_hit_pos: Vec<(u64, azalea::Vec3)>,
    /// 服务器发来的攻击速度(没收到前按原版空手的 4)。azalea 不处理属性包,这里自己记
    pub attack_speed: Option<f64>,
    /// 服务器给的攻击距离(entity_interaction_range 属性,没收到前按原版 3;修为高的服务器会更远)
    pub reach_limit: Option<f64>,
    /// 攻击蓄力从哪一 tick 开始算:出手、换了手上物品的种类都从头算(原版客户端和服务器都这样)
    pub charge_since: u64,
    /// 上一 tick 手上拿的物品种类
    pub held_kind: String,
    /// 追怪模式的中心点(世界, 位置):上线时站的地方;换了世界、被传送了就以新位置为中心
    pub anchor: Option<(String, azalea::Vec3)>,
    /// 追怪:正在寻路;上一次下寻路指令的 tick 和目标点(目标没怎么动就不重下)
    pub chasing: bool,
    pub chase_goal: Option<(u64, azalea::Vec3)>,
    /// 半径里没怪,正走回中心
    pub chase_back: bool,
    /// 上一 tick 的位置:一 tick 跳了好几格就是被传送了(进副本、/home、死了重生),追怪的中心点跟着换
    pub last_pos: Option<azalea::Vec3>,
    /// 手上的武器低于耐久保护、又没别的可换(auto_weapon 算):刷怪停手,免得打碎
    pub weapon_worn: bool,
    /// 弓、弩:开始拉弓 / 装填的 tick(按着右键);松手、换了手上的东西就清掉
    pub draw_since: Option<u64>,
    /// 弓、弩:哪一 tick 把视角对准了哪只怪。松手射箭时服务器按上一次收到的视角算方向,要先对准一 tick 再松
    pub aimed_at: Option<(azalea::ecs::entity::Entity, u64)>,
    /// 弩:上一次射出去的 tick。射完要等服务器发来「弩空了」,网络慢的话这几 tick 里弩看着还装着,别再按一次右键
    pub last_shot: u64,
}

impl CombatState {
    /// 重新进服(上线、重连、换子服)时清掉上一次的:打过哪些怪、追怪的中心点、回点指令发没发过……
    /// 只留每分钟击杀(界面显示)、攻击速度和攻击距离(服务器还会再发,先用着)
    pub fn reset_session(&mut self) {
        *self = Self {
            recent_kills: std::mem::take(&mut self.recent_kills),
            attack_speed: self.attack_speed,
            reach_limit: self.reach_limit,
            // 回点指令从进服这一刻开始计时
            last_hit_at: Some(Instant::now()),
            ..Default::default()
        };
    }

    /// 实际按多远打:服务器给的攻击距离(没收到按原版 3)减去设置里的余量,最少 0.5 格
    pub fn attack_range(&self, margin: f64) -> f64 {
        (self.reach_limit.unwrap_or(3.0) - margin.clamp(0.1, 2.0)).max(0.5)
    }

    /// 蓄满要几 tick:原版 20 / 攻击速度。1.8 攻击手感的服务器把攻击速度发成很大的数,蓄满只要 1 tick
    pub fn charge_ticks(&self) -> f64 {
        20.0 / self.attack_speed.unwrap_or(4.0).max(0.01)
    }

    /// 蓄满了没有。原版往后看半 tick;要等不止一两 tick 的再多等 1 tick,
    /// 服务器那边的计时可能比我们晚一拍,差一点就不是满伤害、剑也扫不出去
    pub fn charged(&self, now: u64) -> bool {
        let need = self.charge_ticks();
        let margin = if need > 1.5 { 1.0 } else { 0.0 };
        now.saturating_sub(self.charge_since) as f64 + 0.5 >= need + margin
    }
}

/// 吃东西的运行状态
#[derive(Component, Default)]
pub struct EatState {
    /// 开吃的时间,吃的时候刷怪钓鱼都停手
    pub since: Option<Instant>,
    /// 吃之前手上拿的格子,吃完换回去
    pub prev_slot: Option<u8>,
    pub last_try: Option<Instant>,
}

impl EatState {
    /// 正在吃
    pub fn busy(&self) -> bool {
        self.since.is_some_and(|t| t.elapsed().as_millis() < 2600)
    }
    /// 正在吃,或者已经把吃的换到手上、等着下一轮吃:这段时间刷怪、换武器、钓鱼都让开
    pub fn active(&self) -> bool {
        self.busy() || self.prev_slot.is_some()
    }
}

/// 背包里每种物品的数量,和上一刻比多出来的就是捡到的/钓到的
#[derive(Component, Default)]
pub struct InvWatch {
    pub counts: HashMap<String, i32>,
    pub ready: bool,
    /// 这个时刻之前多出来的东西算钓鱼的渔获
    pub catch_until: Option<Instant>,
}

/// 上线时间、给界面算速率用
#[derive(Component)]
pub struct Session {
    pub since: Instant,
    pub last_online_tick: Instant,
    pub max_health: f32,
    /// 这次上线时的累计渔获,算"每小时渔获"用
    pub catches_base: Option<u64>,
}

impl Default for Session {
    fn default() -> Self {
        Self {
            since: Instant::now(),
            last_online_tick: Instant::now(),
            max_health: 20.0,
            catches_base: None,
        }
    }
}

/// 界面卡片上的提示(饿了没吃的、没鱼竿了……),30 秒没再出现就消失
#[derive(Component, Default)]
pub struct Alerts {
    pub items: Vec<(String, Instant)>,
}

impl Alerts {
    pub fn push(&mut self, text: impl Into<String>) {
        let text = text.into();
        self.items.retain(|(t, _)| *t != text);
        self.items.push((text, Instant::now()));
    }
    pub fn current(&mut self) -> Vec<String> {
        self.items.retain(|(_, at)| at.elapsed().as_secs() < 30);
        self.items.iter().map(|(t, _)| t.clone()).collect()
    }
}

/// 右键使用手上的东西(抛竿/收竿、吃东西),相当于对着空气右键。
///
/// 不走 azalea 的 StartUseItemEvent:它按准星结果只发一个包,对着方块只发"对方块使用"、对着实体只发"右键实体"。
/// 原版右键这两样没起作用时(拿着鱼竿对着石头、对着别的玩家)会接着发一次"使用物品"。实测两个号站一起、
/// 一个号重连后,准星前面多了个旧实体,azalea 每次都只发右键实体,竿再也抛不出去。
/// 鱼竿会挥手(原版 use 返回 SUCCESS),吃东西不挥
pub fn use_held_item(
    commands: &mut Commands,
    bot: Entity,
    prediction: &mut azalea::interact::BlockStatePredictionHandler,
    look: &azalea::entity::LookDirection,
    swing: bool,
) {
    use azalea::protocol::packets::game::{ServerboundUseItem, s_interact::InteractionHand};
    let seq = prediction.start_predicting();
    commands.trigger(azalea::packet::game::SendGamePacketEvent::new(
        bot,
        ServerboundUseItem {
            hand: InteractionHand::MainHand,
            seq,
            y_rot: look.y_rot(),
            x_rot: look.x_rot(),
        },
    ));
    if swing {
        commands.trigger(azalea::interact::SwingArmEvent { entity: bot });
    }
}

/// 读本地玩家血量(没进服之前没有这个组件)
pub fn health_of(h: Option<&Health>) -> f32 {
    h.map(|h| h.0).unwrap_or(0.0)
}
