//! 生存:自动吃东西、血太少下线保命、刷怪时自动换武器。

use std::time::{Duration, Instant};

use azalea::{
    ecs::prelude::*,
    entity::{Dead, LocalEntity, LookDirection, inventory::Inventory, metadata::Health},
    interact::BlockStatePredictionHandler,
    inventory::{ContainerClickEvent, SetSelectedHotbarSlotEvent},
    local_player::Hunger,
};
use azalea_inventory::operations::{ClickOperation, SwapClick};

use crate::{
    config::Mode,
    items::{self, HOTBAR_START, MAIN_START},
    runtime::{Alerts, BotSettings, CombatState, EatState, TickCount, use_held_item},
    state::Shared,
};

/// 吃完(2.6 秒)换回原来的格子;饿了就挑快捷栏里最顶饱的吃,快捷栏没有就从背包里换一个上来
#[allow(clippy::type_complexity)]
pub fn auto_eat(
    tick: Res<TickCount>,
    mut commands: Commands,
    mut bots: Query<
        (
            Entity,
            &BotSettings,
            &Inventory,
            &Hunger,
            Option<&Health>,
            &mut EatState,
            &mut Alerts,
            &mut BlockStatePredictionHandler,
            &LookDirection,
        ),
        (With<LocalEntity>, Without<Dead>),
    >,
    shared: Res<Shared>,
) {
    if !tick.0.is_multiple_of(5) {
        return;
    }
    for (bot, settings, inv, hunger, health, mut eat, mut alerts, mut prediction, look) in &mut bots {
        // 开着界面(箱子、插件菜单)时什么都不做:真人开着界面切不了快捷栏、也吃不了东西,关了再接着
        if inv.id != 0 {
            continue;
        }
        // 吃完了:换回原来的格子
        if eat.since.is_some() && !eat.busy() {
            eat.since = None;
            if let Some(prev) = eat.prev_slot.take() {
                commands.trigger(SetSelectedHotbarSlotEvent { entity: bot, slot: prev });
            }
            continue;
        }
        if eat.busy() {
            continue;
        }
        let cfg = settings.cfg();
        let survival = &cfg.survival;
        if !survival.auto_eat {
            continue;
        }
        let hp = health.map(|h| h.0).unwrap_or(20.0);
        let hungry = hunger.food <= survival.eat_food_below || (hp <= survival.eat_health_below && hunger.food < 20);
        if !hungry {
            // 换上吃的以后又不饿了(饱食度自己回上来了):把格子换回去
            if let Some(prev) = eat.prev_slot.take() {
                commands.trigger(SetSelectedHotbarSlotEvent { entity: bot, slot: prev });
            }
            continue;
        }
        if eat.last_try.is_some_and(|t| t.elapsed() < Duration::from_secs(4)) {
            continue;
        }

        let slots = inv.inventory_menu.slots();
        let rank = |i: usize| items::food_rank(&slots[i], &survival.food_blacklist, &survival.extra_foods);
        let best_in = |range: std::ops::Range<usize>| range.filter_map(|i| rank(i).map(|r| (i, r))).max_by_key(|&(_, r)| r);
        let best_hotbar = best_in(HOTBAR_START..HOTBAR_START + 9);
        let best_main = best_in(MAIN_START..HOTBAR_START);
        let best = best_hotbar.into_iter().chain(best_main).map(|(_, r)| r).max();
        // 手上已经是最该吃的(上一轮刚切过来):直接吃。辟谷丹这类排在普通食物前面,手上是面包、快捷栏有丹就先换丹
        let held = HOTBAR_START + inv.selected_hotbar_slot as usize;
        if rank(held).is_some_and(|r| best.is_some_and(|b| r >= b)) {
            eat.last_try = Some(Instant::now());
            use_held_item(&mut commands, bot, &mut prediction, look, false);
            eat.since = Some(Instant::now());
            shared.log(&settings.name, "info", format!("饱食度 {}、血量 {:.0},开吃", hunger.food, hp));
            continue;
        }
        let slot = match best_hotbar {
            Some((i, r)) if best_main.is_none_or(|(_, m)| m <= r) => (i - HOTBAR_START) as u8,
            _ => {
                // 快捷栏没吃的(或者背包里有更该吃的):把背包里的换到当前格吃,吃完这格里是吃的,原来那件被换去背包了,
                // 下一轮换武器/鱼竿会再换回来
                let Some((from, _)) = best_main else {
                    alerts.push("饿了,但背包里没有能吃的");
                    continue;
                };
                commands.trigger(ContainerClickEvent {
                    entity: bot,
                    window_id: 0,
                    operation: ClickOperation::Swap(SwapClick {
                        source_slot: from as u16,
                        target_slot: inv.selected_hotbar_slot,
                    }),
                });
                inv.selected_hotbar_slot
            }
        };
        // 先把吃的拿到手上,下一轮(5 tick 后)再吃:切格子的包 azalea 在 tick 里稍后才发,
        // 这一轮就吃的话服务器可能先收到"使用"后收到"切格子",吃的是原来那格
        if eat.prev_slot.is_none() {
            eat.prev_slot = Some(inv.selected_hotbar_slot);
        }
        if slot != inv.selected_hotbar_slot {
            commands.trigger(SetSelectedHotbarSlotEvent { entity: bot, slot });
        }
    }
}

/// 血量掉到设定值以下就下线保命(交给引擎,它会取消自动重连)
pub fn quit_on_low_health(
    bots: Query<(&BotSettings, Option<&Health>), (With<LocalEntity>, Without<Dead>, With<Hunger>)>,
    shared: Res<Shared>,
) {
    for (settings, health) in &bots {
        let limit = settings.cfg().survival.quit_health_below;
        let Some(hp) = health.map(|h| h.0) else { continue };
        if limit <= 0.0 || hp <= 0.0 || hp > limit {
            continue;
        }
        let mut requests = shared.stop_requests.lock();
        if !requests.iter().any(|(n, _)| n == &settings.name) {
            requests.push((settings.name.clone(), format!("血量只剩 {hp:.1},下线保命")));
        }
    }
}

/// 刷怪时手上拿最好的武器;快要坏的换下来。快捷栏没有武器就从背包里换一把到当前格。
/// 手上的武器低于耐久保护、又没别的可换,就让刷怪停手并提示(不然会一直打到碎)
pub fn auto_weapon(
    tick: Res<TickCount>,
    mut commands: Commands,
    mut bots: Query<(Entity, &BotSettings, &Inventory, &EatState, &mut CombatState, &mut Alerts), (With<LocalEntity>, Without<Dead>)>,
) {
    if !tick.0.is_multiple_of(10) {
        return;
    }
    for (bot, settings, inv, eat, mut combat, mut alerts) in &mut bots {
        let cfg = settings.cfg();
        if cfg.mode != Mode::Farm || eat.active() || inv.id != 0 {
            continue;
        }
        let keep = cfg.combat.weapon_keep_percent;
        let kind = cfg.combat.weapon;
        let slots = inv.inventory_menu.slots();
        // 按「用什么打」挑:近战挑最好的剑斧,弓、弩只认对应的那一种
        let usable = |i: usize| {
            let s = &slots[i];
            let score = items::weapon_score_for(s, kind);
            (score > 0 && items::durability_percent(s) >= keep.max(1)).then_some(score)
        };
        let held = HOTBAR_START + inv.selected_hotbar_slot as usize;
        let best_hotbar = (HOTBAR_START..HOTBAR_START + 9)
            .filter_map(|i| usable(i).map(|s| (i, s)))
            .max_by_key(|&(_, s)| s);
        let best_main = (MAIN_START..HOTBAR_START)
            .filter_map(|i| usable(i).map(|s| (i, s)))
            .max_by_key(|&(_, s)| s);
        let held_score = usable(held).unwrap_or(0);
        // 手上是武器但已经低于耐久保护:能换(开了自动换武器、有别的能用的)就换,换不了就停手
        let worn = items::weapon_score_for(&slots[held], kind) > 0 && held_score == 0;
        let replaceable = cfg.combat.auto_weapon && (best_hotbar.is_some() || best_main.is_some());
        combat.weapon_worn = worn && !replaceable;
        if combat.weapon_worn {
            alerts.push(format!("武器耐久低于 {keep}%,没有别的武器可换,停手了"));
        }
        if !cfg.combat.auto_weapon {
            continue;
        }

        match (best_hotbar, best_main) {
            (Some((i, s)), main) if main.is_none_or(|(_, m)| m <= s) => {
                if i != held && s > held_score {
                    commands.trigger(SetSelectedHotbarSlotEvent {
                        entity: bot,
                        slot: (i - HOTBAR_START) as u8,
                    });
                }
            }
            (_, Some((from, s))) if s > held_score => {
                commands.trigger(ContainerClickEvent {
                    entity: bot,
                    window_id: 0,
                    operation: ClickOperation::Swap(SwapClick {
                        source_slot: from as u16,
                        target_slot: inv.selected_hotbar_slot,
                    }),
                });
            }
            _ => {}
        }
    }
}
