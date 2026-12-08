// 和 Rust 端对应的类型与命令。字段名照 serde 的输出(Rust 结构体字段原名,蛇形)。
import { invoke } from "@tauri-apps/api/core";

export type Mode = "idle" | "farm" | "fish";
export type TargetSort = "angle" | "nearest" | "lowest_health";
export type FullAction = "stop" | "drop_junk" | "command";
export type Status = "offline" | "connecting" | "online" | "reconnecting";

export interface CombatConfig {
  range: number;
  targets: string[];
  include_enderman: boolean;
  include_zombified_piglin: boolean;
  ignore_named: boolean;
  ignore_tamed: boolean;
  ignore_baby: boolean;
  sort: TargetSort;
  interval_ticks: number;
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

export interface AccountConfig {
  name: string;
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
}

export const api = {
  appInfo: () => invoke<AppInfo>("app_info"),
  views: () => invoke<BotView[]>("get_views"),
  config: () => invoke<AppConfig>("get_config"),
  saveConfig: (config: AppConfig) => invoke<void>("save_config", { config }),
  start: (name: string) => invoke<void>("start", { name }),
  stop: (name: string) => invoke<void>("stop", { name }),
  startAll: () => invoke<void>("start_all"),
  stopAll: () => invoke<void>("stop_all"),
  chat: (name: string, text: string) => invoke<void>("chat", { name, text }),
  dropSlot: (name: string, slot: number) => invoke<void>("drop_slot", { name, slot }),
  selectSlot: (name: string, slot: number) => invoke<void>("select_slot", { name, slot }),
  logs: (name: string, after: number) => invoke<LogLine[]>("get_logs", { name, after }),
  map: (name: string) => invoke<MapView | null>("get_map", { name }),
  stopMap: () => invoke<void>("stop_map"),
  stats: () => invoke<Record<string, AccountStats>>("get_stats"),
  resetStats: (name: string) => invoke<void>("reset_stats", { name }),
  openDataDir: () => invoke<void>("open_data_dir"),
};

/** 新号的默认配置(和 Rust 的 Default 一致) */
export function newAccount(name: string, password: string): AccountConfig {
  return {
    name,
    password,
    enabled: true,
    mode: "farm",
    combat: {
      range: 2.6,
      targets: [],
      include_enderman: false,
      include_zombified_piglin: true,
      ignore_named: true,
      ignore_tamed: true,
      ignore_baby: false,
      sort: "angle",
      interval_ticks: 1,
      auto_weapon: true,
      weapon_keep_percent: 3,
    },
    fishing: {
      recast_secs: 45,
      rod_keep_durability: 3,
      yaw: null,
      pitch: null,
      when_full: "drop_junk",
      junk: ["leather_boots", "rotten_flesh", "stick", "string", "bowl", "lily_pad", "tripwire_hook", "ink_sac", "bone", "leather"],
      full_command: "",
    },
    survival: {
      auto_eat: true,
      eat_food_below: 14,
      eat_health_below: 10,
      food_blacklist: ["rotten_flesh", "spider_eye", "poisonous_potato", "pufferfish", "suspicious_stew", "chorus_fruit"],
      quit_health_below: 0,
      respawn_commands: [],
    },
    automation: { join_commands: [], keyword_rules: [], timed_rules: [], idle_secs: 0, idle_command: "" },
  };
}
