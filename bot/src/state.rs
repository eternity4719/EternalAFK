//! 引擎和界面共用的数据:每个号的实时快照、日志、统计。ECS 里的系统写,界面线程读,全部走锁。

use std::{
    collections::{BTreeMap, HashMap, VecDeque},
    sync::Arc,
};

use azalea::{app::Plugin, ecs::prelude::*, prelude::bevy_ecs};
use chrono::{Local, NaiveDate};
use parking_lot::{Mutex, RwLock};
use serde::{Deserialize, Serialize};

/// 一个号在界面上显示的样子
#[derive(Clone, Debug, Default, Serialize)]
pub struct BotView {
    pub name: String,
    pub status: Status,
    /// 状态说明(掉线原因、正在做什么)
    pub status_text: String,
    pub mode: String,
    pub world: String,
    pub pos: Option<[f64; 3]>,
    pub yaw: f32,
    pub pitch: f32,
    pub health: f32,
    pub max_health: f32,
    pub food: u32,
    pub xp_level: u32,
    pub xp_progress: f32,
    pub held_slot: u8,
    /// 背包 46 格,按原版玩家背包编号:0 合成结果、1~4 合成格、5~8 盔甲、9~35 背包、36~44 快捷栏、45 副手
    pub inventory: Vec<SlotView>,
    /// 正在做什么(界面上的一行字)
    pub activity: String,
    pub kills: u64,
    pub kills_per_min: f32,
    pub attacks: u64,
    pub catches: u64,
    pub catches_per_hour: f32,
    pub online_secs: u64,
    pub mobs_near: u32,
    pub players_near: Vec<NearPlayer>,
    pub ping: i32,
    pub tps: f32,
    pub warnings: Vec<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    #[default]
    Offline,
    Connecting,
    Online,
    Reconnecting,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SlotView {
    /// 物品 id,不带 minecraft: 前缀;空格是空字符串
    pub id: String,
    pub count: i32,
    /// 剩余耐久 / 最大耐久,没有耐久的为 0
    pub durability: i32,
    pub max_durability: i32,
    /// 自定义名字(纯文本)
    pub name: String,
    pub enchanted: bool,
}

#[derive(Clone, Debug, Serialize)]
pub struct NearPlayer {
    pub name: String,
    pub distance: f32,
    /// 方位角(度,0 = 正北,顺时针)
    pub bearing: f32,
}

/// 周围地形俯视图:以号为中心的方块颜色,按行(北到南)存
#[derive(Clone, Debug, Default, Serialize)]
pub struct MapView {
    pub size: u32,
    pub center: [i32; 2],
    /// 每格 0xRRGGBB,没加载的为 -1
    pub colors: Vec<i32>,
    /// 每格相对号脚下的高度差(画阴影用)
    pub heights: Vec<i16>,
    pub dots: Vec<MapDot>,
    pub yaw: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct MapDot {
    pub dx: f32,
    pub dz: f32,
    /// mob / player / item
    pub kind: &'static str,
    pub label: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct LogLine {
    pub seq: u64,
    /// 本地时间 HH:MM:SS
    pub time: String,
    /// chat / info / warn / kill / catch
    pub kind: &'static str,
    pub text: String,
    /// 聊天带的颜色和样式,按段拆开(只有聊天有,别的日志是空的)
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub spans: Vec<ChatSpan>,
}

/// 聊天里样式相同的一段字
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct ChatSpan {
    pub t: String,
    /// 颜色 #rrggbb,没有就用界面默认色
    #[serde(skip_serializing_if = "Option::is_none")]
    pub c: Option<String>,
    #[serde(skip_serializing_if = "is_false")]
    pub b: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub i: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub u: bool,
    #[serde(skip_serializing_if = "is_false")]
    pub s: bool,
}

impl ChatSpan {
    pub fn same_style(&self, other: &ChatSpan) -> bool {
        (&self.c, self.b, self.i, self.u, self.s) == (&other.c, other.b, other.i, other.u, other.s)
    }
}

fn is_false(v: &bool) -> bool {
    !*v
}

/// 每个号最近的日志,界面带着 seq 来拉增量
#[derive(Default)]
pub struct LogBook {
    next_seq: u64,
    lines: HashMap<String, VecDeque<LogLine>>,
}

const LOG_KEEP: usize = 400;

impl LogBook {
    pub fn push(&mut self, name: &str, kind: &'static str, text: impl Into<String>, spans: Vec<ChatSpan>) {
        self.next_seq += 1;
        let time = Local::now().format("%H:%M:%S").to_string();
        let line = LogLine { seq: self.next_seq, time, kind, text: text.into(), spans };
        let buf = self.lines.entry(name.to_lowercase()).or_default();
        buf.push_back(line);
        while buf.len() > LOG_KEEP {
            buf.pop_front();
        }
    }

    pub fn since(&self, name: &str, after: u64) -> Vec<LogLine> {
        self.lines
            .get(&name.to_lowercase())
            .map(|b| b.iter().filter(|l| l.seq > after).cloned().collect())
            .unwrap_or_default()
    }
}

/// 一个号的累计统计(落盘)
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountStats {
    pub kills: BTreeMap<String, u64>,
    pub catches: BTreeMap<String, u64>,
    /// 挂机期间背包里多出来的东西(刷怪掉落、钓鱼都算)
    pub gained: BTreeMap<String, u64>,
    pub online_secs: u64,
    pub attacks: u64,
    pub casts: u64,
    /// 按天的击杀/渔获总数,画折线用
    pub daily: BTreeMap<NaiveDate, DayStats>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct DayStats {
    pub kills: u64,
    pub catches: u64,
    pub gained: u64,
    pub online_secs: u64,
}

impl AccountStats {
    fn today(&mut self) -> &mut DayStats {
        self.daily.entry(Local::now().date_naive()).or_default()
    }
    pub fn add_kill(&mut self, kind: &str) {
        *self.kills.entry(kind.to_owned()).or_default() += 1;
        self.today().kills += 1;
    }
    pub fn add_catch(&mut self, item: &str, count: u64) {
        *self.catches.entry(item.to_owned()).or_default() += count;
        self.today().catches += count;
    }
    pub fn add_gained(&mut self, item: &str, count: u64) {
        *self.gained.entry(item.to_owned()).or_default() += count;
        self.today().gained += count;
    }
    pub fn add_online(&mut self, secs: u64) {
        self.online_secs += secs;
        self.today().online_secs += secs;
    }
    pub fn total_kills(&self) -> u64 {
        self.kills.values().sum()
    }
    pub fn total_catches(&self) -> u64 {
        self.catches.values().sum()
    }
}

/// 引擎、ECS 系统和界面共享的一切
#[derive(Resource, Clone, Default)]
pub struct Shared {
    pub views: Arc<RwLock<BTreeMap<String, BotView>>>,
    pub maps: Arc<RwLock<HashMap<String, MapView>>>,
    pub logs: Arc<Mutex<LogBook>>,
    /// 按游戏名小写
    pub stats: Arc<Mutex<BTreeMap<String, AccountStats>>>,
    /// ECS 里要求某个号下线的(血太少保命、没鱼竿了),引擎轮询处理:(游戏名, 原因)
    pub stop_requests: Arc<Mutex<Vec<(String, String)>>>,
    /// 界面正在看哪个号的地形图(只给这一个画,省事)
    pub map_target: Arc<RwLock<Option<String>>>,
}

impl Shared {
    pub fn log(&self, name: &str, kind: &'static str, text: impl Into<String>) {
        self.logs.lock().push(name, kind, text, Vec::new());
    }

    /// 记一条聊天,带颜色
    pub fn log_chat(&self, name: &str, text: impl Into<String>, spans: Vec<ChatSpan>) {
        self.logs.lock().push(name, "chat", text, spans);
    }

    pub fn stats_mut<R>(&self, name: &str, f: impl FnOnce(&mut AccountStats) -> R) -> R {
        let mut stats = self.stats.lock();
        f(stats.entry(name.to_lowercase()).or_default())
    }

    /// 改某个号的视图;还没有就建一个
    pub fn view_mut<R>(&self, name: &str, f: impl FnOnce(&mut BotView) -> R) -> R {
        let mut views = self.views.write();
        let view = views.entry(name.to_lowercase()).or_insert_with(|| BotView { name: name.to_owned(), ..Default::default() });
        f(view)
    }
}

/// 把 Shared 塞进 ECS
pub struct SharedPlugin(pub Shared);

impl Plugin for SharedPlugin {
    fn build(&self, app: &mut azalea::app::App) {
        app.insert_resource(self.0.clone());
    }
}
