//! 配置:全局设置 + 每个账号一份。界面改完整份写回 JSON,引擎拿到新配置当场生效(不用重启账号)。

use serde::{Deserialize, Serialize};

/// 默认服务器:永恒世界
pub const DEFAULT_SERVER: &str = "1.mcyyy.com";

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    /// 默认服务器地址,可带端口;号自己填了服务器的连自己的
    pub server: String,
    pub accounts: Vec<AccountConfig>,
    /// 掉线后等多久重连(秒,在这个区间里随机取),避开服务器重启那一阵别一窝蜂冲上去
    pub reconnect_min_secs: u32,
    pub reconnect_max_secs: u32,
    /// 多个号一起启动时,每个号之间隔几秒
    pub stagger_secs: u32,
    /// 打开程序就把启用的号全部上线
    pub auto_start: bool,
    /// 开机自动打开程序
    pub launch_at_login: bool,
    /// 关窗口时缩到托盘继续挂机,而不是退出
    pub close_to_tray: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            server: DEFAULT_SERVER.to_owned(),
            accounts: Vec::new(),
            reconnect_min_secs: 10,
            reconnect_max_secs: 30,
            stagger_secs: 5,
            auto_start: false,
            launch_at_login: false,
            close_to_tray: true,
        }
    }
}

impl AppConfig {
    /// 这个号实际连的服务器:自己填了就用自己的,没填用默认的
    pub fn server_of<'a>(&'a self, account: &'a AccountConfig) -> &'a str {
        let own = account.server.trim();
        if own.is_empty() { self.server.trim() } else { own }
    }

    /// 同一个服务器的号归一组(地址不分大小写)
    pub fn server_key_of(&self, account: &AccountConfig) -> String {
        self.server_of(account).to_lowercase()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct AccountConfig {
    /// 游戏名(离线服的名字就是账号;正版号是微软账号里的游戏名)
    pub name: String,
    /// 这个号连的服务器,空 = 用设置里的默认服务器
    pub server: String,
    pub auth: AuthKind,
    /// AuthMe 密码。落盘时由界面层加密,内核拿到的是明文
    pub password: String,
    /// 参与"全部启动"
    pub enabled: bool,
    pub mode: Mode,
    pub combat: CombatConfig,
    pub fishing: FishingConfig,
    pub survival: SurvivalConfig,
    pub automation: AutomationConfig,
}

impl Default for AccountConfig {
    fn default() -> Self {
        Self {
            name: String::new(),
            server: String::new(),
            auth: AuthKind::Offline,
            password: String::new(),
            enabled: true,
            mode: Mode::Farm,
            combat: CombatConfig::default(),
            fishing: FishingConfig::default(),
            survival: SurvivalConfig::default(),
            automation: AutomationConfig::default(),
        }
    }
}

/// 怎么进服
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthKind {
    /// 离线登录:只报个名字,给没开正版验证的服务器用
    Offline,
    /// 微软正版登录,令牌见 [`crate::microsoft`]
    Microsoft,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// 只挂着不动
    Idle,
    /// 站桩刷怪
    Farm,
    /// 自动钓鱼
    Fish,
}

/// 刷怪用什么打
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WeaponKind {
    /// 剑、斧这些,贴身打
    Melee,
    /// 弓:拉满再射(mcMMO 箭术)
    Bow,
    /// 弩:装填再射(mcMMO 弩术)
    Crossbow,
}

impl WeaponKind {
    /// 用远程武器(弓、弩)
    pub fn ranged(self) -> bool {
        self != WeaponKind::Melee
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TargetSort {
    /// 离准星最近(转头幅度最小)
    Angle,
    Nearest,
    LowestHealth,
}

/// 默认打的生物:敌对生物,加上僵尸猪灵(猪灵塔)。监守者、嘎枝打不动,末影龙、凋灵不是站桩能打的,默认不勾;
/// 末影人、猪灵这类中立的打了会招来一群,要打自己勾
pub const DEFAULT_MOBS: &[&str] = &[
    "zombie",
    "husk",
    "drowned",
    "zombie_villager",
    "skeleton",
    "stray",
    "bogged",
    "parched",
    "wither_skeleton",
    "creeper",
    "spider",
    "cave_spider",
    "witch",
    "slime",
    "magma_cube",
    "blaze",
    "ghast",
    "phantom",
    "silverfish",
    "endermite",
    "vex",
    "vindicator",
    "pillager",
    "evoker",
    "illusioner",
    "ravager",
    "guardian",
    "elder_guardian",
    "shulker",
    "hoglin",
    "zoglin",
    "piglin_brute",
    "breeze",
    "camel_husk",
    "zombie_nautilus",
    "giant",
    "zombified_piglin",
];

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct CombatConfig {
    /// 用什么打:近战,或者弓、弩隔着一段距离射
    pub weapon: WeaponKind,
    /// 弓、弩射多远的怪(格,眼睛到怪中心):太近的不射(免得被围),越远 mcMMO 给的经验越多,太远射不准
    pub ranged_min: f64,
    pub ranged_max: f64,
    /// 攻击距离余量(格):实际按「服务器给的攻击距离 - 这个数」打(眼睛沿视线到怪的碰撞箱)。
    /// 服务器给的距离是玩家的 entity_interaction_range 属性(原版 3,有的服务器修为、装备会加),从属性包里读。
    /// 怪在动,服务器那边看到的位置差一点,实测按满距离打 Grim 会报超出 0.03~0.07 的 Reach,默认留 0.4(原版就是 2.6)
    pub range_margin: f64,
    /// 打哪些实体(实体 id,不带 minecraft:;玩家是 player),界面上弹窗勾选
    pub mobs: Vec<String>,
    /// 不打起了名字的(命名牌起名的宠物之类)。默认关:有的服务器副本里的怪全带名字
    pub ignore_named: bool,
    pub ignore_tamed: bool,
    pub ignore_baby: bool,
    pub sort: TargetSort,
    /// 两次出手之间隔几 tick。1 = 每 tick 一下(原版连点的上限,每下只打一只)
    pub interval_ticks: u32,
    /// 追着怪打:攻击距离里没怪时,走到中心点(上线时站的位置)半径内最近的怪旁边去打,没怪了走回中心。
    /// 默认关(刷怪塔站桩用不着)
    pub chase: bool,
    /// 追怪的半径(格,从中心点算)
    pub chase_radius: f64,
    /// 自动换上快捷栏里最好的武器
    pub auto_weapon: bool,
    /// 武器剩余耐久低于这个百分比就换下来,别打碎
    pub weapon_keep_percent: u32,
}

impl CombatConfig {
    /// 弓、弩的射程(近, 远):两个数填反了就对调,不然一只都不射
    pub fn ranged_span(&self) -> (f64, f64) {
        (self.ranged_min.min(self.ranged_max), self.ranged_min.max(self.ranged_max))
    }
}

impl Default for CombatConfig {
    fn default() -> Self {
        Self {
            weapon: WeaponKind::Melee,
            ranged_min: 8.0,
            ranged_max: 24.0,
            range_margin: 0.4,
            mobs: DEFAULT_MOBS.iter().map(|s| s.to_string()).collect(),
            ignore_named: false,
            ignore_tamed: true,
            ignore_baby: false,
            sort: TargetSort::Angle,
            interval_ticks: 1,
            chase: false,
            chase_radius: 16.0,
            auto_weapon: true,
            weapon_keep_percent: 3,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct FishingConfig {
    /// 抛出去这么久还没咬钩就收回重抛(秒)
    pub recast_secs: u32,
    /// 鱼竿剩余耐久低于这个数就换另一根;带经验修补的照样换,换下来的放背包里慢慢修不了,所以留得少一点
    pub rod_keep_durability: u32,
    /// 固定朝向(度);不填就用进服时的朝向
    pub yaw: Option<f32>,
    pub pitch: Option<f32>,
    /// 背包满了怎么办
    pub when_full: FullAction,
    /// when_full = drop_junk 时丢掉的东西(物品 id)
    pub junk: Vec<String>,
    /// when_full = command 时执行的指令
    pub full_command: String,
}

impl Default for FishingConfig {
    fn default() -> Self {
        Self {
            recast_secs: 45,
            rod_keep_durability: 3,
            yaw: None,
            pitch: None,
            when_full: FullAction::DropJunk,
            junk: [
                "leather_boots",
                "rotten_flesh",
                "stick",
                "string",
                "bowl",
                "lily_pad",
                "tripwire_hook",
                "ink_sac",
                "bone",
                "leather",
            ]
            .map(String::from)
            .to_vec(),
            full_command: String::new(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FullAction {
    /// 停下不钓了
    Stop,
    /// 丢掉垃圾接着钓
    DropJunk,
    /// 执行一条指令(比如服务器的出售指令)
    Command,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct SurvivalConfig {
    pub auto_eat: bool,
    /// 饱食度低于等于这个就吃
    pub eat_food_below: u32,
    /// 血量低于等于这个也吃(吃东西才能回血)
    pub eat_health_below: f32,
    /// 不吃的东西
    pub food_blacklist: Vec<String>,
    /// 名字里带这些字、能吃的东西也吃,而且比普通食物先吃:插件做的丹药之类(没有饱食度,原版不算食物),
    /// 默认永恒世界的辟谷丹(吃一粒一小时不饿)
    pub extra_foods: Vec<String>,
    /// 血量低于这个就下线保命,0 = 不管
    pub quit_health_below: f32,
    /// 死了重生后执行的指令
    pub respawn_commands: Vec<String>,
}

impl Default for SurvivalConfig {
    fn default() -> Self {
        Self {
            auto_eat: true,
            eat_food_below: 14,
            eat_health_below: 10.0,
            food_blacklist: [
                "rotten_flesh",
                "spider_eye",
                "poisonous_potato",
                "pufferfish",
                "suspicious_stew",
                "chorus_fruit",
            ]
            .map(String::from)
            .to_vec(),
            extra_foods: vec!["辟谷丹".to_owned()],
            quit_health_below: 0.0,
            respawn_commands: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct AutomationConfig {
    /// 进服后执行的指令(比如 /home 刷怪点)
    pub join_commands: Vec<String>,
    /// 聊天里出现关键字就执行
    pub keyword_rules: Vec<KeywordRule>,
    /// 每隔几分钟执行一次
    pub timed_rules: Vec<TimedRule>,
    /// 刷怪模式下连续这么多秒没打到怪就执行 idle_command(0 = 不管)
    pub idle_secs: u32,
    pub idle_command: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct KeywordRule {
    pub keyword: String,
    pub commands: Vec<String>,
    /// 触发后同一条规则多久内不再触发(秒)
    pub cooldown_secs: u32,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct TimedRule {
    pub every_minutes: u32,
    pub commands: Vec<String>,
}
