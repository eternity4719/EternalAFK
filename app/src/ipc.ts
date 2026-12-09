// 和 Rust 端对应的类型与命令。字段名照 serde 的输出(Rust 结构体字段原名,蛇形)。
import { invoke } from "@tauri-apps/api/core";

/** 安卓版:没有窗口按钮、托盘、数据文件夹,界面按手机屏幕排 */
export const IS_ANDROID = navigator.userAgent.includes("Android");

export type Mode = "idle" | "farm" | "fish";
export type TargetSort = "angle" | "nearest" | "lowest_health";
export type FullAction = "stop" | "drop_junk" | "command";
export type Status = "offline" | "connecting" | "online" | "reconnecting";

export interface CombatConfig {
  range: number;
  /** 打哪些实体(实体 id;玩家是 player) */
  mobs: string[];
  ignore_named: boolean;
  ignore_tamed: boolean;
  ignore_baby: boolean;
  sort: TargetSort;
  interval_ticks: number;
  /** 追着怪打(以上线时站的位置为中心) */
  chase: boolean;
  chase_radius: number;
  auto_weapon: boolean;
  weapon_keep_percent: number;
}

export interface FishingConfig {
  recast_secs: number;
  rod_keep_durability: number;
  yaw: number | null;
  pitch: number | null;
  when_full: FullAction;
  junk: string[];
  full_command: string;
}

export interface SurvivalConfig {
  auto_eat: boolean;
  eat_food_below: number;
  eat_health_below: number;
  food_blacklist: string[];
  quit_health_below: number;
  respawn_commands: string[];
}

export interface KeywordRule {
  keyword: string;
  commands: string[];
  cooldown_secs: number;
}

export interface TimedRule {
  every_minutes: number;
  commands: string[];
}

export interface AutomationConfig {
  join_commands: string[];
  keyword_rules: KeywordRule[];
  timed_rules: TimedRule[];
  idle_secs: number;
  idle_command: string;
}

/** 离线登录(只报名字,没开正版验证的服)/ 微软正版登录 */
export type AuthKind = "offline" | "microsoft";

export interface AccountConfig {
  name: string;
  auth: AuthKind;
  password: string;
  enabled: boolean;
  mode: Mode;
  combat: CombatConfig;
  fishing: FishingConfig;
  survival: SurvivalConfig;
  automation: AutomationConfig;
}

export interface AppConfig {
  server: string;
  accounts: AccountConfig[];
  reconnect_min_secs: number;
  reconnect_max_secs: number;
  stagger_secs: number;
  auto_start: boolean;
  launch_at_login: boolean;
  close_to_tray: boolean;
}

export interface SlotView {
  id: string;
  count: number;
  durability: number;
  max_durability: number;
  name: string;
  enchanted: boolean;
  /** 名字的颜色样式(没有自定义名字就没有) */
  name_spans?: ChatSpan[];
  /** 物品说明,一行一组 */
  lore?: ChatSpan[][];
}

/** 服务器给号打开的界面(箱子、插件菜单……) */
export interface MenuView {
  /** 界面编号,点格子时带回去 */
  id: number;
  title: ChatSpan[];
  /** 全部格子,下标就是格子号;[player_start..] 是自己的背包和快捷栏 */
  slots: SlotView[];
  player_start: number;
  /** 界面部分一行几格 */
  cols: number;
  /** 鼠标上拿着的 */
  carried: SlotView;
}

export interface NearPlayer {
  name: string;
  distance: number;
  bearing: number;
}

export interface BotView {
  name: string;
  status: Status;
  status_text: string;
  mode: string;
  world: string;
  pos: [number, number, number] | null;
  yaw: number;
  pitch: number;
  health: number;
  max_health: number;
  food: number;
  xp_level: number;
  xp_progress: number;
  held_slot: number;
  inventory: SlotView[];
  /** 服务器打开的界面,没开是 null */
  menu: MenuView | null;
  activity: string;
  kills: number;
  kills_per_min: number;
  attacks: number;
  catches: number;
  catches_per_hour: number;
  online_secs: number;
  mobs_near: number;
  players_near: NearPlayer[];
  ping: number;
  tps: number;
  warnings: string[];
}

export interface MapDot {
  dx: number;
  dz: number;
  kind: "mob" | "player" | "item";
  label: string;
}

export interface MapView {
  size: number;
  center: [number, number];
  colors: number[];
  heights: number[];
  dots: MapDot[];
  yaw: number;
}

export interface LogLine {
  seq: number;
  time: string;
  kind: "chat" | "info" | "warn" | "kill" | "catch";
  text: string;
  /** 聊天的颜色和样式,按段拆开(只有聊天有) */
  spans?: ChatSpan[];
}

/** 聊天里样式相同的一段:t 字,c 颜色 #rrggbb,b 粗体,i 斜体,u 下划线,s 删除线 */
export interface ChatSpan {
  t: string;
  c?: string;
  b?: boolean;
  i?: boolean;
  u?: boolean;
  s?: boolean;
}

export interface DayStats {
  kills: number;
  catches: number;
  gained: number;
  online_secs: number;
}

export interface AccountStats {
  kills: Record<string, number>;
  catches: Record<string, number>;
  gained: Record<string, number>;
  online_secs: number;
  attacks: number;
  casts: number;
  daily: Record<string, DayStats>;
}

export interface AppInfo {
  version: string;
  data_dir: string;
  password_lost: boolean;
  /** 配置文件坏了,原文件改名成这个留在数据文件夹里(没坏是 null) */
  broken_config: string | null;
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  views: () => invoke<BotView[]>("get_views"),
  config: () => invoke<AppConfig>("get_config"),
  /** 新号的默认设置(默认值只在内核写一份) */
  defaultAccount: () => invoke<AccountConfig>("default_account"),
  saveConfig: (config: AppConfig) => invoke<void>("save_config", { config }),
  start: (name: string) => invoke<void>("start", { name }),
  stop: (name: string) => invoke<void>("stop", { name }),
  startAll: () => invoke<void>("start_all"),
  stopAll: () => invoke<void>("stop_all"),
  chat: (name: string, text: string) => invoke<void>("chat", { name, text }),
  dropSlot: (name: string, slot: number) => invoke<void>("drop_slot", { name, slot }),
  menuClick: (name: string, window: number, slot: number, button: "left" | "right" | "shift") =>
    invoke<void>("menu_click", { name, window, slot, button }),
  menuClose: (name: string) => invoke<void>("menu_close", { name }),
  selectSlot: (name: string, slot: number) => invoke<void>("select_slot", { name, slot }),
  logs: (name: string, after: number) => invoke<LogLine[]>("get_logs", { name, after }),
  map: (name: string) => invoke<MapView | null>("get_map", { name }),
  stopMap: () => invoke<void>("stop_map"),
  stats: () => invoke<Record<string, AccountStats>>("get_stats"),
  resetStats: (name: string) => invoke<void>("reset_stats", { name }),
  openDataDir: () => invoke<void>("open_data_dir"),
  /** 微软登录:要登录码(url 已经带上了这串码) */
  msLoginStart: () => invoke<{ code: string; url: string }>("ms_login_start"),
  /** 微软登录:等玩家在浏览器里登完,返回游戏名;取消了报「已取消」 */
  msLoginWait: () => invoke<string>("ms_login_wait"),
  msLoginCancel: () => invoke<void>("ms_login_cancel"),
  /** 安卓版退出:号下线、统计落盘再结束进程 */
  quitApp: () => invoke<void>("quit_app"),
};
