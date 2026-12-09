//! 物品相关的小工具:物品 id、耐久、食物、武器排名,以及玩家背包的格子编号。

use azalea_inventory::{
    ItemStack,
    components::{ChargedProjectiles, CustomName, Damage, Enchantments, Food, ItemName, Lore, MaxDamage},
};

use crate::{
    config::WeaponKind,
    state::{ChatSpan, chat_spans},
};

/// 原版玩家背包菜单的格子编号
pub const MAIN_START: usize = 9;
pub const HOTBAR_START: usize = 36;
pub const OFFHAND: usize = 45;
pub const SLOT_COUNT: usize = 46;

/// 物品 id,去掉 minecraft: 前缀;空格返回空串
pub fn item_id(stack: &ItemStack) -> String {
    if stack.is_empty() {
        return String::new();
    }
    strip_ns(stack.kind().to_str()).to_owned()
}

pub fn strip_ns(id: &str) -> &str {
    id.strip_prefix("minecraft:").unwrap_or(id)
}

/// (剩余耐久, 最大耐久),没有耐久的返回 None
pub fn durability(stack: &ItemStack) -> Option<(i32, i32)> {
    let data = stack.as_present()?;
    let max = data.get_component::<MaxDamage>()?.amount;
    if max <= 0 {
        return None;
    }
    let damage = data.get_component::<Damage>().map(|d| d.amount).unwrap_or(0);
    Some((max - damage, max))
}

pub fn custom_name(stack: &ItemStack) -> String {
    stack
        .as_present()
        .and_then(|d| d.component_patch.get::<CustomName>().map(|n| n.name.to_string()))
        .unwrap_or_default()
}

/// 名字的颜色样式:自定义名字优先,其次插件常用的物品名组件;都没有就是空的(界面按物品 id 显示中文名)
pub fn name_spans(stack: &ItemStack) -> Vec<ChatSpan> {
    let Some(data) = stack.as_present() else { return Vec::new() };
    let name = data
        .component_patch
        .get::<CustomName>()
        .map(|n| &n.name)
        .or_else(|| data.component_patch.get::<ItemName>().map(|n| &n.name));
    name.map(chat_spans).unwrap_or_default()
}

/// 物品说明(lore),每行拆成带颜色的段
pub fn lore(stack: &ItemStack) -> Vec<Vec<ChatSpan>> {
    stack
        .as_present()
        .and_then(|d| d.component_patch.get::<Lore>().map(|l| l.lines.iter().map(chat_spans).collect()))
        .unwrap_or_default()
}

pub fn is_enchanted(stack: &ItemStack) -> bool {
    stack
        .as_present()
        .and_then(|d| d.component_patch.get::<Enchantments>().map(|e| !e.levels.is_empty()))
        .unwrap_or(false)
}

/// 能吃的东西:有食物组件、不在黑名单里
pub fn is_food(stack: &ItemStack, blacklist: &[String]) -> bool {
    let Some(data) = stack.as_present() else { return false };
    if data.get_component::<Food>().is_none() {
        return false;
    }
    let id = item_id(stack);
    !blacklist.iter().any(|b| strip_ns(b) == id)
}

/// 食物的饱食度,挑最顶饱的吃
pub fn food_value(stack: &ItemStack) -> i32 {
    stack.as_present().and_then(|d| d.get_component::<Food>().map(|f| f.nutrition)).unwrap_or(0)
}

/// 武器排名:剑优先(能横扫),再到斧、三叉戟、锤;同类按材质。0 = 不是武器
pub fn weapon_score(stack: &ItemStack) -> i32 {
    let id = item_id(stack);
    let kind = if id.ends_with("_sword") {
        400
    } else if id.ends_with("_axe") {
        300
    } else if id == "trident" {
        250
    } else if id == "mace" {
        200
    } else {
        return 0;
    };
    let material = if id.starts_with("netherite") {
        60
    } else if id.starts_with("diamond") {
        50
    } else if id.starts_with("iron") {
        40
    } else if id.starts_with("copper") {
        35
    } else if id.starts_with("stone") {
        30
    } else if id.starts_with("golden") {
        20
    } else {
        10
    };
    let enchant = if is_enchanted(stack) { 5 } else { 0 };
    kind + material + enchant
}

/// 按刷怪用的武器种类给分(0 = 不是这种武器):近战照 weapon_score,弓、弩只认对应的那一种,带附魔的优先
pub fn weapon_score_for(stack: &ItemStack, kind: WeaponKind) -> i32 {
    let want = match kind {
        WeaponKind::Melee => return weapon_score(stack),
        WeaponKind::Bow => "bow",
        WeaponKind::Crossbow => "crossbow",
    };
    if item_id(stack) != want {
        return 0;
    }
    100 + if is_enchanted(stack) { 5 } else { 0 }
}

/// 弓、弩能射的箭(普通箭、药箭、光灵箭)
pub fn is_arrow(stack: &ItemStack) -> bool {
    matches!(item_id(stack).as_str(), "arrow" | "tipped_arrow" | "spectral_arrow")
}

/// 弩已经装好了箭(射一下就出去)
pub fn crossbow_loaded(stack: &ItemStack) -> bool {
    stack.as_present().and_then(|d| d.get_component::<ChargedProjectiles>()).is_some_and(|c| !c.items.is_empty())
}

pub fn is_rod(stack: &ItemStack) -> bool {
    item_id(stack) == "fishing_rod"
}

/// 剩余耐久比例(没耐久的当满)
pub fn durability_percent(stack: &ItemStack) -> u32 {
    durability(stack).map(|(left, max)| (left.max(0) as u32) * 100 / max as u32).unwrap_or(100)
}
