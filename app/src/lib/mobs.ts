// 选「打哪些生物」用的实体目录:按原版的敌对/中立/被动分组,只放活的、能打的实体(船、箭、展示实体这些不列)。
// 默认勾哪些由内核定(config.rs 的 DEFAULT_MOBS),这里只管分组和说明。

export interface MobGroup {
  key: string;
  title: string;
  hint?: string;
  ids: string[];
}

export const MOB_GROUPS: MobGroup[] = [
  {
    key: "hostile",
    title: "敌对生物",
    hint: "监守者、嘎枝打不动,默认不勾",
    ids: [
      "zombie", "husk", "drowned", "zombie_villager", "skeleton", "stray", "bogged", "parched", "wither_skeleton", "creeper",
      "spider", "cave_spider", "witch", "slime", "magma_cube", "blaze", "ghast", "phantom", "silverfish", "endermite", "vex",
      "vindicator", "pillager", "evoker", "illusioner", "ravager", "guardian", "elder_guardian", "shulker", "hoglin", "zoglin",
      "piglin_brute", "breeze", "camel_husk", "zombie_nautilus", "giant", "warden", "creaking",
    ],
  },
  {
    key: "neutral",
    title: "中立生物",
    hint: "平时不主动打人,打了会还手;末影人、猪灵、狼会招来一群",
    ids: ["zombified_piglin", "enderman", "piglin", "wolf", "bee", "llama", "trader_llama", "polar_bear", "panda", "dolphin", "iron_golem", "goat", "nautilus"],
  },
  {
    key: "passive",
    title: "被动生物",
    ids: [
      "cow", "pig", "sheep", "chicken", "rabbit", "mooshroom", "horse", "donkey", "mule", "camel", "skeleton_horse", "zombie_horse",
      "cat", "ocelot", "fox", "parrot", "frog", "tadpole", "turtle", "armadillo", "sniffer", "strider", "happy_ghast", "bat",
      "squid", "glow_squid", "axolotl", "cod", "salmon", "tropical_fish", "pufferfish", "villager", "wandering_trader", "allay",
      "snow_golem", "copper_golem",
    ],
  },
  {
    key: "boss",
    title: "Boss",
    hint: "站着不动基本打不到,别指望挂机打",
    ids: ["ender_dragon", "wither"],
  },
  {
    key: "player",
    title: "玩家和人偶",
    hint: "会打附近的真人玩家,和长得像玩家的实体(人偶、伪装成玩家的怪);你自己挂的其他号不会打",
    ids: ["player", "mannequin"],
  },
];

/** 目录里有的所有 id */
export const KNOWN_MOBS = new Set(MOB_GROUPS.flatMap((g) => g.ids));
