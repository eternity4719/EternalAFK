// 和 Rust 端对应的类型与命令。字段名照 serde 的输出(Rust 结构体字段原名,蛇形)。
// 同一套界面跑在三个地方:电脑版、安卓版(Tauri 命令),网页版/Docker 版(HTTP 接口,命令名和参数一样)。
import { invoke as tauriInvoke } from "@tauri-apps/api/core";
import { openUrl } from "@tauri-apps/plugin-opener";

/** 在 Tauri 程序里(电脑版、安卓版) */
const IS_TAURI = "__TAURI_INTERNALS__" in window;
/** 安卓版:没有窗口按钮、托盘、数据文件夹,界面按手机屏幕排 */
export const IS_ANDROID = IS_TAURI && navigator.userAgent.includes("Android");
/** 网页版(Docker 版):浏览器打开,要登录;没有托盘、开机自启、数据文件夹 */
export const IS_WEB = !IS_TAURI;
/** 电脑版(有窗口按钮、托盘) */
export const IS_DESKTOP = IS_TAURI && !IS_ANDROID;
/** 触屏(没有鼠标悬停、右键是长按):安卓版,或者手机浏览器打开网页版 */
export const IS_TOUCH = window.matchMedia("(pointer: coarse)").matches;

/** 网页版会话过期(服务器重启、在别处退出登录):界面回到登录页 */
export const LOGGED_OUT_EVENT = "afk-logged-out";

/** 调后端:Tauri 里走命令,网页版 POST /api/<命令名>。出错都是抛一条中文字符串,和 Tauri 一样 */
async function invoke<T>(cmd: string, args?: Record<string, unknown>): Promise<T> {
  if (IS_TAURI) return tauriInvoke<T>(cmd, args);
  const res = await fetch(`/api/${cmd}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(args ?? {}),
  });
  const body = await res.json().catch(() => `请求失败(${res.status})`);
  if (res.status === 401) window.dispatchEvent(new Event(LOGGED_OUT_EVENT));
  if (!res.ok) throw body;
  return body as T;
}

/** 用浏览器打开外部链接(官网、微软登录页):Tauri 里交给系统浏览器,网页版开新标签页 */
export function openExternal(url: string) {
  if (IS_TAURI) return void openUrl(url);
  window.open(url, "_blank", "noopener,noreferrer");
}

/** 网页版的登录(电脑版、安卓版用不着) */
export const web = {
  session: () => fetch("/api/session").then((r) => r.json() as Promise<{ logged_in: boolean }>),
  login: async (password: string) => {
    const res = await fetch("/api/login", { method: "POST", headers: { "Content-Type": "application/json" }, body: JSON.stringify({ password }) });
    if (!res.ok) throw await res.json().catch(() => "登录失败");
  },
  logout: () => fetch("/api/logout", { method: "POST" }).then(() => window.dispatchEvent(new Event(LOGGED_OUT_EVENT))),
};

export type Mode = "idle" | "farm" | "fish";
export type TargetSort = "angle" | "nearest" | "lowest_health";
export type WeaponKind = "melee" | "bow" | "crossbow";
export type FullAction = "stop" | "drop_junk" | "command";
export type Status = "offline" | "connecting" | "online" | "reconnecting";

export interface CombatConfig {
  /** 用什么打:近战,或者弓、弩隔着一段距离射 */
  weapon: WeaponKind;
  /** 弓、弩射多远的怪(格) */
  ranged_min: number;
  ranged_max: number;
  /** 攻击距离余量:按服务器给的攻击距离减去它打 */
  range_margin: number;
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
  /** 名字里带这些字的也当吃的,先吃(插件做的丹药) */
  extra_foods: string[];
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
  /** 这个号连的服务器,空 = 用设置里的默认服务器 */
  server: string;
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
  /** 实际按多远打(服务器给的攻击距离减去余量) */
  attack_range: number;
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
  /** 转视角:原版角度,水平 0 朝南、90 朝西、180 朝北、-90 朝东;俯仰正数低头 */
  look: (name: string, yaw: number, pitch: number) => invoke<void>("look", { name, yaw, pitch }),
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
