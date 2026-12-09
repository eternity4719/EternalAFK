//! 自动钓鱼:抛竿 → 等浮漂的"咬钩"标记 → 收竿 → 停顿一下再抛。
//!
//! 咬钩看浮漂实体的 DATA_BITING(原版服务器在鱼咬钩时置真并同步给客户端),不靠浮漂速度包:
//! Canvas 开着速度包过滤,浮漂不发速度包。浮漂是不是自己的,看它生成包里的 data 字段(抛竿者的实体编号)。
//! 换竿:手上的竿耐久不够了,换快捷栏里另一根,快捷栏没有就从背包换上来;一根能用的都没有就停下提示。

use std::time::{Duration, Instant};

use azalea::prelude::bevy_ecs;
use azalea::{
    chat::SendChatEvent,
    core::entity_id::MinecraftEntityId,
    ecs::prelude::*,
    entity::{
        Dead, LocalEntity, LookDirection,
        indexing::EntityIdIndex,
        inventory::Inventory,
        metadata::{Biting, FishingBobber, HookedEntity},
    },
    interact::BlockStatePredictionHandler,
    inventory::{ContainerClickEvent, SetSelectedHotbarSlotEvent},
    packet::game::ReceiveGamePacketEvent,
    protocol::packets::game::ClientboundGamePacket,
    registry::builtin::EntityKind,
};
use azalea_inventory::operations::{ClickOperation, SwapClick, ThrowClick};
use rand::Rng;

use crate::{
    config::{FullAction, Mode},
    items::{self, HOTBAR_START, MAIN_START, strip_ns},
    runtime::{Alerts, BotSettings, EatState, InvWatch, TickCount, use_held_item},
    state::Shared,
};

#[derive(Component, Default)]
pub struct FishState {
    pub phase: Phase,
    /// 自己当前的浮漂(服务器的实体编号)
    pub bobber: Option<MinecraftEntityId>,
    pub casts: u64,
    pub last_full_action: Option<Instant>,
}

#[derive(Default, Clone, Copy, Debug)]
pub enum Phase {
    /// 收竿后停一会儿再抛
    #[default]
    Idle,
    Cooldown(Instant),
    /// 抛出去了,等浮漂生成
    Casting(Instant),
    /// 浮漂在水里,等咬钩
    Waiting(Instant),
}

impl FishState {
    /// 界面上显示的一句话
    pub fn describe(&self) -> String {
        match self.phase {
            Phase::Idle | Phase::Cooldown(_) => "准备抛竿".into(),
            Phase::Casting(_) => "抛竿中".into(),
            Phase::Waiting(t) => format!("等鱼上钩 {} 秒", t.elapsed().as_secs()),
        }
    }
}

/// 认自己的浮漂:生成包里实体类型是浮漂、data 是自己的实体编号
pub fn track_bobbers(
    mut events: MessageReader<ReceiveGamePacketEvent>,
    mut bots: Query<(&MinecraftEntityId, &mut FishState), With<LocalEntity>>,
) {
    for event in events.read() {
        let ClientboundGamePacket::AddEntity(p) = event.packet.as_ref() else {
            continue;
        };
        if p.entity_type != EntityKind::FishingBobber {
            continue;
        }
        let Ok((me, mut fish)) = bots.get_mut(event.entity) else { continue };
        tracing::debug!("浮漂生成 id={:?} 主人={} 我={}", p.id, p.data, me.0);
        if p.data == me.0 {
            fish.bobber = Some(p.id);
        }
    }
}

#[allow(clippy::type_complexity)]
pub fn fishing_tick(
    tick: Res<TickCount>,
    mut commands: Commands,
    mut bots: Query<
        (
            Entity,
            &BotSettings,
            &Inventory,
            &EntityIdIndex,
            &mut LookDirection,
            &mut FishState,
            &EatState,
            &mut InvWatch,
            &mut Alerts,
            &mut BlockStatePredictionHandler,
        ),
        (With<LocalEntity>, Without<Dead>),
    >,
    bobbers: Query<(&Biting, &HookedEntity), With<FishingBobber>>,
    mut chat: MessageWriter<SendChatEvent>,
    shared: Res<Shared>,
) {
    for (bot, settings, inv, index, mut look, mut fish, eat, mut watch, mut alerts, mut prediction) in &mut bots {
        let cfg = settings.cfg();
        if cfg.mode != Mode::Fish {
            fish.phase = Phase::Idle;
            continue;
        }
        let fishing = &cfg.fishing;
        if eat.active() || inv.id != 0 {
            continue;
        }

        // 固定朝向
        if fishing.yaw.is_some() || fishing.pitch.is_some() {
            let yaw = fishing.yaw.unwrap_or(look.y_rot());
            let pitch = fishing.pitch.unwrap_or(look.x_rot());
            if (look.y_rot() - yaw).abs() > 0.01 || (look.x_rot() - pitch).abs() > 0.01 {
                look.update(azalea::entity::LookDirection::new(yaw, pitch));
            }
        }

        // 背包满了
        if tick.0.is_multiple_of(40)
            && empty_slots(inv) == 0
            && handle_full(bot, settings, inv, &mut fish, &mut commands, &mut chat, &mut alerts)
        {
            continue;
        }

        let bobber = fish.bobber.and_then(|id| index.get_by_minecraft_entity(id));

        match fish.phase {
            Phase::Idle => {
                if !ensure_rod(bot, inv, fishing.rod_keep_durability, &mut commands, &mut alerts) {
                    continue;
                }
                use_held_item(&mut commands, bot, &mut prediction, &look, true);
                fish.bobber = None;
                fish.phase = Phase::Casting(Instant::now());
                fish.casts += 1;
                shared.stats_mut(&settings.name, |s| s.casts += 1);
            }
            Phase::Cooldown(until) => {
                if Instant::now() >= until {
                    fish.phase = Phase::Idle;
                }
            }
            Phase::Casting(at) => {
                if bobber.is_some() {
                    fish.phase = Phase::Waiting(Instant::now());
                } else if at.elapsed() > Duration::from_secs(3) {
                    // 没抛出去(手上不是竿、被打断),过一会儿重来
                    fish.phase = Phase::Cooldown(Instant::now() + Duration::from_secs(1));
                }
            }
            Phase::Waiting(since) => {
                let Some(entity) = bobber else {
                    // 浮漂没了(收回、挂到东西上被拉回、超出范围)
                    fish.phase = Phase::Cooldown(Instant::now() + Duration::from_millis(500));
                    continue;
                };
                let Ok((biting, hooked)) = bobbers.get(entity) else { continue };
                let timeout = since.elapsed() > Duration::from_secs(fishing.recast_secs.max(5) as u64);
                if biting.0 {
                    use_held_item(&mut commands, bot, &mut prediction, &look, true);
                    // 收竿后 3 秒内背包多出来的算渔获
                    watch.catch_until = Some(Instant::now() + Duration::from_secs(3));
                    let pause = rand::rng().random_range(500..1300);
                    fish.phase = Phase::Cooldown(Instant::now() + Duration::from_millis(pause));
                } else if hooked.0 != 0 || timeout {
                    // 钩到了生物/玩家,或者太久没咬钩:收回重抛
                    use_held_item(&mut commands, bot, &mut prediction, &look, true);
                    fish.phase = Phase::Cooldown(Instant::now() + Duration::from_millis(800));
                }
            }
        }
    }
}

/// 手上拿一根耐久够的鱼竿;返回 false 表示没有能用的
fn ensure_rod(bot: Entity, inv: &Inventory, keep: u32, commands: &mut Commands, alerts: &mut Alerts) -> bool {
    let slots = inv.inventory_menu.slots();
    let good = |i: usize| items::is_rod(&slots[i]) && items::durability(&slots[i]).is_none_or(|(left, _)| left > keep as i32);
    let held = HOTBAR_START + inv.selected_hotbar_slot as usize;
    if good(held) {
        return true;
    }
    if let Some(i) = (HOTBAR_START..HOTBAR_START + 9).find(|&i| good(i)) {
        commands.trigger(SetSelectedHotbarSlotEvent {
            entity: bot,
            slot: (i - HOTBAR_START) as u8,
        });
        return false;
    }
    if let Some(from) = (MAIN_START..HOTBAR_START).find(|&i| good(i)) {
        commands.trigger(ContainerClickEvent {
            entity: bot,
            window_id: 0,
            operation: ClickOperation::Swap(SwapClick {
                source_slot: from as u16,
                target_slot: inv.selected_hotbar_slot,
            }),
        });
        return false;
    }
    alerts.push("没有能用的鱼竿了");
    false
}

fn empty_slots(inv: &Inventory) -> usize {
    let slots = inv.inventory_menu.slots();
    (MAIN_START..HOTBAR_START + 9).filter(|&i| slots[i].is_empty()).count()
}

/// 背包满了:丢垃圾 / 执行指令 / 停下。返回 true 表示这一轮先别钓
fn handle_full(
    bot: Entity,
    settings: &BotSettings,
    inv: &Inventory,
    fish: &mut FishState,
    commands: &mut Commands,
    chat: &mut MessageWriter<SendChatEvent>,
    alerts: &mut Alerts,
) -> bool {
    let cfg = settings.cfg();
    let fishing = &cfg.fishing;
    match fishing.when_full {
        FullAction::DropJunk => {
            let slots = inv.inventory_menu.slots();
            let junk: Vec<usize> = (MAIN_START..HOTBAR_START + 9)
                .filter(|&i| {
                    let id = items::item_id(&slots[i]);
                    !id.is_empty() && fishing.junk.iter().any(|j| strip_ns(j.trim()) == id)
                })
                .take(4)
                .collect();
            if junk.is_empty() {
                alerts.push("背包满了,也没有能丢的垃圾,先停钓");
                return true;
            }
            for slot in junk {
                commands.trigger(ContainerClickEvent {
                    entity: bot,
                    window_id: 0,
                    operation: ClickOperation::Throw(ThrowClick::All { slot: slot as u16 }),
                });
            }
            false
        }
        FullAction::Command => {
            if fish.last_full_action.is_none_or(|t| t.elapsed() > Duration::from_secs(60)) && !fishing.full_command.trim().is_empty() {
                let cmd = fishing.full_command.trim();
                let content = if cmd.starts_with('/') { cmd.to_owned() } else { format!("/{cmd}") };
                chat.write(SendChatEvent { entity: bot, content });
                fish.last_full_action = Some(Instant::now());
            }
            alerts.push("背包满了,已执行设置的指令");
            true
        }
        FullAction::Stop => {
            alerts.push("背包满了,已停钓");
            true
        }
    }
}
