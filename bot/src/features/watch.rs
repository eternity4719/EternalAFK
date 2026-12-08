//! 背包变化统计:每 5 tick 数一遍背包里各物品的数量,比上次多出来的记进统计。
//! 收竿后 3 秒内多出来的算渔获,其余算"挂机所得"(刷怪掉落、别人给的都算)。

use std::{collections::HashMap, time::Instant};

use azalea::{
    ecs::prelude::*,
    entity::{Dead, LocalEntity, inventory::Inventory},
};

use crate::{
    items::{self, MAIN_START, SLOT_COUNT},
    runtime::{BotSettings, InvWatch, TickCount},
    state::Shared,
};

pub fn watch_inventory(
    tick: Res<TickCount>,
    mut bots: Query<(&BotSettings, &Inventory, &mut InvWatch), (With<LocalEntity>, Without<Dead>)>,
    shared: Res<Shared>,
) {
    if !tick.0.is_multiple_of(5) {
        return;
    }
    for (settings, inv, mut watch) in &mut bots {
        let slots = inv.inventory_menu.slots();
        let mut counts: HashMap<String, i32> = HashMap::new();
        // 背包 + 快捷栏 + 副手,不算盔甲和合成格
        for stack in &slots[MAIN_START..SLOT_COUNT] {
            if stack.is_empty() {
                continue;
            }
            *counts.entry(items::item_id(stack)).or_default() += stack.count();
        }
        // 鼠标上拿着的也算,不然挪格子的那一下会被当成少了又多了
        if !inv.carried.is_empty() {
            *counts.entry(items::item_id(&inv.carried)).or_default() += inv.carried.count();
        }
        // 背包整个是空的:多半是进服、重生时服务器还没把背包同步过来,别拿它当基准,
        // 不然同步回来那一下整背包都算成"捡到的"(实测重连几次,捡到的橙色陶瓦虚高到渔获的十倍)
        if counts.is_empty() {
            continue;
        }

        if watch.ready {
            let catching = watch.catch_until.is_some_and(|t| Instant::now() < t);
            for (id, &now) in &counts {
                let before = watch.counts.get(id).copied().unwrap_or(0);
                if now <= before {
                    continue;
                }
                let gained = (now - before) as u64;
                if catching {
                    shared.stats_mut(&settings.name, |s| s.add_catch(id, gained));
                    shared.log(&settings.name, "catch", format!("钓到 {id} ×{gained}"));
                } else {
                    shared.stats_mut(&settings.name, |s| s.add_gained(id, gained));
                }
            }
        }
        watch.counts = counts;
        watch.ready = true;
    }
}
