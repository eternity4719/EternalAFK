//! 站桩刷怪。严格按原版客户端做得到的来,服务器的反作弊(Grim 之类)一条都不会触发:
//!
//! - 每 tick 最多打一只(原版一次点击只打准星对着的那一个实体);
//! - 只打看得见的(从眼睛到怪的视线不能被方块挡住,和原版准星取目标一样用方块轮廓判);
//! - 按服务器给的攻击距离(原版 3,修为、装备会加)减去余量(默认 0.4)打,眼睛沿视线到怪碰撞箱的距离。怪在动、会被击退,
//!   服务器那边的位置比我们看到的远一两 tick 的路,按满距离打 Grim 会报 Reach;正在远离的、可能被横扫击退的再多留余量;
//! - 先转头再出手:这一 tick 把视角转向目标,攻击包 azalea 排到下一 tick 发,服务器收到攻击时最近一次视角正对着它;
//! - 出手后挥手(azalea 的攻击自带);吃东西、用物品时不打。
//!
//! 弓、弩(练 mcMMO 箭术、弩术)走另一条路:射程里看得见的怪按原版箭的弹道算仰角(见 ranged.rs),弹道上没方块挡着才射;
//! 弓按住右键拉满再松手,弩按住装填、松手,装好了对准再右键射。
//!
//! 怪各自有 10 tick 受伤无敌时间,这段时间里不打它(没伤害,只会把它往外推),范围里有别的怪就轮着打。

use std::time::{Duration, Instant};

use azalea::pathfinder::{GotoEvent, PathfinderOpts, StopPathfindingEvent, goals::RadiusGoal};
use azalea::{
    Vec3,
    attack::AttackEvent,
    bot::direction_looking_at,
    core::aabb::Aabb,
    ecs::prelude::*,
    entity::indexing::EntityIdIndex,
    entity::{
        Dead, EntityKindComponent, LocalEntity, LookDirection, Physics, Position,
        dimensions::EntityDimensions,
        inventory::Inventory,
        metadata::{AbstractAgeableBaby, CustomName, Health, PiglinBaby, Tame, ZoglinBaby, ZombieBaby},
    },
    local_player::WorldHolder,
    packet::game::ReceiveGamePacketEvent,
    physics::clip::{BlockShapeType, ClipContext, FluidPickType, clip},
    protocol::packets::game::ClientboundGamePacket,
    world::WorldName,
};
use azalea::{
    core::{attribute_modifier_operation::AttributeModifierOperation, entity_id::MinecraftEntityId},
    registry::builtin::Attribute,
};
use azalea::{
    core::{direction::Direction, position::BlockPos},
    interact::BlockStatePredictionHandler,
    packet::game::SendGamePacketEvent,
    protocol::packets::game::{ServerboundPlayerAction, s_player_action::Action},
};
use azalea_inventory::components::AttributeModifier;
use tracing::debug;

use crate::{
    config::{Mode, TargetSort, WeaponKind},
    features::ranged,
    items::{self, HOTBAR_START, MAIN_START, OFFHAND, strip_ns},
    runtime::{Alerts, BotSettings, CombatState, EatState, TickCount, use_held_item},
    state::Shared,
};

/// 受伤无敌时间(tick):这段时间内再打同一只只算超出上一下的伤害(同一把武器就是零),只会把它击退。
/// 原版是 10,多算一 tick 抵两边的时差
const HURT_COOLDOWN: u64 = 11;

/// 弓、弩射过的怪这么多 tick 内不再射(箭在路上飞、受伤无敌),射别的
const ARROW_COOLDOWN: u64 = 20;

/// 弩射完这么多 tick 内不再射:等服务器把「弩空了」同步过来(手机网络慢的话要好几 tick)
const CROSSBOW_SHOT_GAP: u64 = 10;

/// 打过的怪旁边的怪,这么多 tick 内可能被横扫击退了,打它们要多留余量
const SWEEP_TICKS: u64 = 6;
const SWEEP_MARGIN: f64 = 0.5;

/// 怪碰撞箱往里缩一点再瞄,别瞄在边上被插值误差带出去
const AIM_SHRINK: f64 = 0.1;

#[allow(clippy::type_complexity)]
pub fn combat_tick(
    tick: Res<TickCount>,
    mut bots: Query<
        (
            Entity,
            &BotSettings,
            &Position,
            &EntityDimensions,
            &mut LookDirection,
            &WorldName,
            &WorldHolder,
            &Inventory,
            &mut CombatState,
            &EatState,
            &EntityIdIndex,
            &mut Alerts,
            &mut BlockStatePredictionHandler,
        ),
        (With<LocalEntity>, Without<Dead>),
    >,
    mobs: Query<
        (
            Entity,
            &EntityKindComponent,
            &Physics,
            &WorldName,
            Option<&CustomName>,
            Option<&Health>,
            Option<&Tame>,
            (
                Option<&AbstractAgeableBaby>,
                Option<&ZombieBaby>,
                Option<&PiglinBaby>,
                Option<&ZoglinBaby>,
            ),
        ),
        (Without<LocalEntity>, Without<Dead>),
    >,
    mut attacks: MessageWriter<AttackEvent>,
    mut gotos: MessageWriter<GotoEvent>,
    mut stops: MessageWriter<StopPathfindingEvent>,
    mut commands: Commands,
    shared: Res<Shared>,
) {
    for (bot, settings, pos, dims, mut look, world_name, world, inv, mut state, eat, index, mut alerts, mut prediction) in &mut bots {
        // 一 tick 跳了 8 格以上 = 被传送了,追怪的中心点作废,按新位置重定
        let teleported = state.last_pos.is_some_and(|p| p.distance_to(**pos) > 8.0);
        state.last_pos = Some(**pos);
        if teleported {
            state.anchor = None;
            // 正在追的话这一 tick 只喊停:azalea 先处理寻路再处理停止,同一 tick 发的新寻路会被这个停止吃掉
            if state.chasing {
                stop_chase(bot, &mut state, true, &mut stops);
                continue;
            }
        }
        // 手上东西换了种类,服务器那边蓄力从头算。放在下面几个暂停前面:吃东西、钓鱼时手上换过,
        // 换回剑的那一 tick 也要从头算,不然第一下没蓄力,只有两成伤害
        let held = items::item_id(&inv.inventory_menu.slots()[HOTBAR_START + inv.selected_hotbar_slot as usize]);
        if held != state.held_kind {
            state.held_kind = held;
            state.charge_since = tick.0;
            // 换了手上的东西,服务器那边拉弓 / 装填也断了
            state.draw_since = None;
            state.aimed_at = None;
        }
        let cfg = settings.cfg();
        if cfg.mode != Mode::Farm {
            // 拉着弓换了挂机方式:松手,不然服务器那边一直拉着弓(走路变慢)
            if state.draw_since.take().is_some() {
                release_use_item(&mut commands, bot);
            }
            state.target_name.clear();
            stop_chase(bot, &mut state, false, &mut stops);
            continue;
        }
        let combat = &cfg.combat;
        // 吃东西、开着界面(箱子、菜单)的时候不打:真人开着界面也点不了怪;武器快坏了又没得换也不打
        if eat.active() || inv.container_menu.is_some() || state.weapon_worn {
            stop_chase(bot, &mut state, true, &mut stops);
            continue;
        }
        // 弓、弩:手上得是对的武器(自动换武器会换上),还得有箭;箭用完了停手提示(装好的弩还能射这一发)
        let ranged = combat.weapon.ranged();
        let held_stack = &inv.inventory_menu.slots()[HOTBAR_START + inv.selected_hotbar_slot as usize];
        if ranged {
            let name = if combat.weapon == WeaponKind::Bow { "弓" } else { "弩" };
            if items::weapon_score_for(held_stack, combat.weapon) == 0 {
                // 开着自动换武器、背包里有的话,过一会儿就换上了,不用提示
                let owned = inv.inventory_menu.slots()[MAIN_START..HOTBAR_START + 9]
                    .iter()
                    .any(|s| items::weapon_score_for(s, combat.weapon) > 0);
                if !combat.auto_weapon {
                    alerts.push(format!("手上不是{name},拿上{name}或者打开自动换武器"));
                } else if !owned {
                    alerts.push(format!("背包里没有{name}"));
                }
                // 追怪追到一半手上的弓被换掉了:先停下,别接着走完上一段路
                stop_chase(bot, &mut state, true, &mut stops);
                continue;
            }
            let arrows = inv.inventory_menu.slots()[MAIN_START..=OFFHAND].iter().any(items::is_arrow);
            if !arrows && !items::crossbow_loaded(held_stack) {
                alerts.push("没有箭了,停手");
                stop_chase(bot, &mut state, true, &mut stops);
                continue;
            }
        }
        // 等蓄力满再打:有攻击冷却的服务器上没蓄满伤害很低;1.8 攻击手感的服务器蓄满只要 1 tick,不影响出手
        let can_swing = tick.0.saturating_sub(state.last_attack) >= combat.interval_ticks.max(1) as u64 && state.charged(tick.0);

        let eye = pos.up(dims.eye_height as f64);
        // 服务器给的攻击距离(修为高的更远)减去余量:按满距离打,怪在动,Grim 看到的距离会多出几厘米,报 Reach
        let range = state.attack_range(combat.range_margin);
        let chunks = &world.shared.read().chunks;

        // 追怪的中心点:没有(刚上线、刚被传送)或者换了世界,就以现在的位置为中心
        let radius = combat.chase_radius.clamp(2.0, 96.0);
        let world_key = world_name.to_string();
        if combat.chase && state.anchor.as_ref().is_none_or(|(w, _)| *w != world_key) {
            state.anchor = Some((world_key, **pos));
        }
        let anchor = state.anchor.as_ref().map(|(_, p)| *p).filter(|_| combat.chase);
        // 追怪用:中心点半径内离我们最近的怪(脚下的位置, 距离),和攻击距离里有没有怪
        let mut nearest: Option<(Vec3, f64)> = None;
        let mut any_in_reach = false;

        let mut best: Option<(Entity, Vec3, f64, String)> = None;
        // 弓、弩:射程里看得见的怪(打分, 怪, 瞄的点, 名字),循环完按分数挨个算弹道
        let mut ranged_candidates: Vec<(f64, Entity, Vec3, String)> = Vec::new();
        let (near, far) = combat.ranged_span();
        for (mob, kind, physics, mob_world, name, health, tame, babies) in &mobs {
            // 只打这个号自己正在追踪的实体:重生、传送后 ECS 里会残留它已经不追踪的旧实体,
            // 攻击包要填这个号眼里的实体编号,查不到 azalea 就不发包(只打一行警告)
            if mob_world != world_name || index.get_by_ecs_entity(mob).is_none() {
                continue;
            }
            let id = strip_ns(kind.0.to_str());
            // 打哪些在界面上勾选;别的号自己是 LocalEntity,上面的查询已经排除,勾了玩家也不会打自己挂的号
            if !combat.mobs.iter().any(|m| strip_ns(m.trim()) == id) {
                continue;
            }
            if combat.ignore_named && name.is_some_and(|n| n.0.is_some()) {
                continue;
            }
            if combat.ignore_tamed && tame.is_some_and(|t| t.0) {
                continue;
            }
            let baby = babies.0.is_some_and(|b| b.0)
                || babies.1.is_some_and(|b| b.0)
                || babies.2.is_some_and(|b| b.0)
                || babies.3.is_some_and(|b| b.0);
            if combat.ignore_baby && baby {
                continue;
            }
            if health.is_some_and(|h| h.0 <= 0.0) {
                continue;
            }

            let bbox = physics.bounding_box;
            let center = bbox.get_center();
            if let Some(anchor_pos) = anchor {
                let feet = Vec3::new(center.x, bbox.min.y, center.z);
                let d = feet.distance_to(**pos);
                if feet.distance_to(anchor_pos) <= radius && nearest.is_none_or(|(_, n)| d < n) {
                    nearest = Some((feet, d));
                }
            }
            if ranged {
                // 射程按眼睛到怪中心算;太近的不射(免得被围),太远的射不准
                let dist = eye.distance_to(center);
                if !(near..=far).contains(&dist) {
                    continue;
                }
                let Some(point) = visible_point(chunks, eye, &bbox.deflate_all(AIM_SHRINK)) else {
                    continue;
                };
                any_in_reach = true;
                // 刚射过的先不射(箭在路上、受伤无敌),正在瞄的那只除外
                let aiming = state.aimed_at.is_some_and(|(m, _)| m == mob);
                if !aiming
                    && state
                        .hits
                        .get(&mob)
                        .is_some_and(|(t, _)| tick.0.saturating_sub(*t) < ARROW_COOLDOWN)
                {
                    continue;
                }
                let score = match combat.sort {
                    TargetSort::Angle => angle_to(&look, eye, point),
                    TargetSort::Nearest => dist,
                    TargetSort::LowestHealth => health.map(|h| h.0 as f64).unwrap_or(20.0),
                };
                // 正在瞄的那只优先,别瞄到一半换目标
                ranged_candidates.push((if aiming { f64::MIN } else { score }, mob, point, id.to_owned()));
                continue;
            }
            // 沿视线到碰撞箱的距离(眼睛在箱子里算 0),先按中心粗算,远的不用细看
            let Some(center_reach) = reach_along(&bbox, eye, center) else {
                continue;
            };
            if center_reach > range + 1.5 {
                continue;
            }
            // 瞄哪:中心、头、脚三个点里第一个没被方块挡住的。刷怪塔里怪常常下半身躲在台阶、栅栏后面只露头,
            // 这时还瞄中心,视线先碰到方块,服务器的反作弊判这一下打不中,号一直挥手怪却不掉血
            let aim_point = if center_reach <= range + 0.5 {
                visible_point(chunks, eye, &bbox.deflate_all(AIM_SHRINK))
            } else {
                None
            };
            let aim = aim_point.unwrap_or(center);
            let reach = aim_point.and_then(|p| reach_along(&bbox, eye, p)).unwrap_or(center_reach);
            // 够得着还得看得见:隔着墙、地板的不算,不然追怪时号会为了一只打不着的怪一直站着
            let in_reach = aim_point.is_some() && reach <= range;
            any_in_reach |= in_reach;
            let reach_for_speed = center_reach;
            // 正在远离的怪(刚挨了一剑被击退、或者走开)服务器那边比我们看到的还远一两 tick 的路,
            // 按远离速度多留余量。实测不留的话 Grim 偶尔报 3.02 格的 Reach。
            // 距离每 tick 都记(不只在能出手时记):剑蓄力要 13 tick,只在出手时记的话上一条早过期了,余量永远是 0
            let receding = state
                .prev_reach
                .get(&mob)
                .filter(|(t, _)| tick.0.saturating_sub(*t) <= 5)
                .map(|(t, r)| (reach_for_speed - r) / tick.0.saturating_sub(*t).max(1) as f64)
                .unwrap_or(0.0)
                .max(0.0);
            // 远离速度按中心的距离算(瞄的点会在头和身子之间换,拿它算速度会忽大忽小)
            state.prev_reach.insert(mob, (tick.0, reach_for_speed));
            if !can_swing {
                continue;
            }
            // 受伤无敌时间里再打没有伤害,只会把它往外推,不打
            if state.hits.get(&mob).is_some_and(|(t, _)| tick.0.saturating_sub(*t) < HURT_COOLDOWN) {
                continue;
            }
            // 剑横扫会把挨打那只旁边一格内的怪一起击退 0.4 格,我们这边要过一两 tick 才看得到
            let swept = state
                .recent_hit_pos
                .iter()
                .any(|(t, p)| tick.0.saturating_sub(*t) <= SWEEP_TICKS && p.distance_to(aim) < 2.0);
            let margin = receding * 2.0 + if swept { SWEEP_MARGIN } else { 0.0 };
            // 留了余量还够得着(那就一定在 range 里),再看看得见
            if reach + margin > range || !in_reach {
                continue;
            }

            // 打分越小越优先
            let score = match combat.sort {
                TargetSort::Angle => angle_to(&look, eye, aim),
                TargetSort::Nearest => reach,
                TargetSort::LowestHealth => health.map(|h| h.0 as f64).unwrap_or(20.0),
            };
            if best.as_ref().is_none_or(|b| score < b.2) {
                best = Some((mob, aim, score, id.to_owned()));
            }
        }

        // 追怪:够得着就站住打,够不着就走过去,半径里没怪了走回中心。
        // 拉着弓不能走(原版拉弓会减速,我们走路不减速,服务器那边算的移动会对不上)
        if ranged && state.draw_since.is_some() {
            stop_chase(bot, &mut state, true, &mut stops);
        } else if chase_step(
            bot,
            &mut state,
            **pos,
            anchor,
            nearest,
            any_in_reach,
            tick.0,
            &mut gotos,
            &mut stops,
        ) {
            // 刚喊停,这一 tick 还在走:先别转头出手(边走边转头,服务器那边算的移动会对不上)
            continue;
        }

        if ranged {
            // 按分数挨个算弹道,前几只都被挡住就这 tick 不射
            ranged_candidates.sort_by(|a, b| a.0.total_cmp(&b.0));
            let speed = if combat.weapon == WeaponKind::Bow {
                ranged::BOW_SPEED
            } else {
                ranged::CROSSBOW_SPEED
            };
            let shot = ranged_candidates
                .into_iter()
                .take(5)
                .find_map(|(_, mob, point, id)| ranged::aim(chunks, eye, point, speed).map(|aim| (mob, aim, id)));
            match &shot {
                Some((_, _, id)) => state.target_name.clone_from(id),
                None if !state.chasing => state.target_name.clear(),
                None => {}
            }
            let fired = shoot(
                bot,
                combat.weapon,
                held_stack,
                shot,
                &mut look,
                &mut state,
                &mut commands,
                &mut prediction,
                tick.0,
            );
            if let Some((target, id)) = fired {
                state.hits.insert(target, (tick.0, id.clone()));
                state.last_hit_at = Some(Instant::now());
                state.idle_fired = false;
                state.target_name = id;
                shared.stats_mut(&settings.name, |s| s.attacks += 1);
            }
            continue;
        }

        let Some((target, aim, _, id)) = best else {
            if !state.chasing {
                state.target_name.clear();
            }
            continue;
        };

        // 这一 tick 转头,攻击包下一 tick 发(azalea 的攻击排在下一 tick 的移动包之前)
        look.update(direction_looking_at(eye, aim));
        attacks.write(AttackEvent { entity: bot, target });
        state.last_attack = tick.0;
        state.charge_since = tick.0;
        state.hits.insert(target, (tick.0, id.clone()));
        state.recent_hit_pos.retain(|(t, _)| tick.0.saturating_sub(*t) <= SWEEP_TICKS);
        state.recent_hit_pos.push((tick.0, aim));
        state.last_hit_at = Some(Instant::now());
        state.idle_fired = false;
        if state.target_name != id {
            state.target_name = id;
        }
        shared.stats_mut(&settings.name, |s| s.attacks += 1);
    }
}

/// 弓、弩这一 tick 做什么,射出去了返回(射的哪只, 名字)。
///
/// - 弓:有目标就对准、按下右键开始拉;拉着的时候每 tick 跟着目标转;拉满(21 tick)而且上一 tick 已经对准了,松手。
///   服务器松手时按上一次收到的视角定方向,所以先对准一 tick 再松;拉着弓没目标就一直拉着等。
/// - 弩:没装箭就按住右键装填(不用目标),装好松手;装好了有目标就对准一 tick,再按右键射(射的包带视角)。
#[allow(clippy::too_many_arguments)]
fn shoot(
    bot: Entity,
    weapon: WeaponKind,
    held: &azalea_inventory::ItemStack,
    shot: Option<(Entity, LookDirection, String)>,
    look: &mut LookDirection,
    state: &mut CombatState,
    commands: &mut Commands,
    prediction: &mut BlockStatePredictionHandler,
    now: u64,
) -> Option<(Entity, String)> {
    // 上一 tick 已经对准这只了(服务器手里的视角就是对准它的)
    let aimed = |state: &CombatState, target: Entity| state.aimed_at.is_some_and(|(m, t)| m == target && t < now);
    if weapon == WeaponKind::Crossbow && !items::crossbow_loaded(held) {
        match state.draw_since {
            // 刚松手装填或者刚射完,物品状态要等服务器同步过来,隔几 tick 再按
            None if now.saturating_sub(state.last_attack) >= 5 => {
                use_held_item(commands, bot, prediction, look, false);
                state.draw_since = Some(now);
            }
            Some(since) if now.saturating_sub(since) >= ranged::CROSSBOW_LOAD_TICKS => {
                release_use_item(commands, bot);
                state.draw_since = None;
                state.last_attack = now;
            }
            _ => {}
        }
        return None;
    }
    let Some((target, aim, id)) = shot else {
        // 没目标:弓拉着就拉着等(松手会白射一箭)
        state.aimed_at = None;
        return None;
    };
    if weapon == WeaponKind::Crossbow {
        // 刚射完,服务器那边弩已经空了,只是还没同步过来
        if now.saturating_sub(state.last_shot) < CROSSBOW_SHOT_GAP {
            return None;
        }
        if !aimed(state, target) {
            *look = aim;
            state.aimed_at = Some((target, now));
            return None;
        }
        *look = aim;
        use_held_item(commands, bot, prediction, look, false);
        state.aimed_at = None;
        state.last_attack = now;
        state.last_shot = now;
        return Some((target, id));
    }
    // 弓
    let Some(since) = state.draw_since else {
        *look = aim;
        use_held_item(commands, bot, prediction, look, false);
        state.draw_since = Some(now);
        state.aimed_at = Some((target, now));
        return None;
    };
    if now.saturating_sub(since) >= ranged::BOW_FULL_TICKS && aimed(state, target) {
        release_use_item(commands, bot);
        state.draw_since = None;
        state.aimed_at = None;
        state.last_attack = now;
        return Some((target, id));
    }
    *look = aim;
    state.aimed_at = Some((target, now));
    None
}

/// 松开右键(弓射出去、弩装填完):和原版一样发「松开使用物品」
fn release_use_item(commands: &mut Commands, bot: Entity) {
    commands.trigger(SendGamePacketEvent::new(
        bot,
        ServerboundPlayerAction {
            action: Action::ReleaseUseItem,
            pos: BlockPos::default(),
            direction: Direction::Down,
            seq: 0,
        },
    ));
}

/// 有怪死了(服务器广播实体事件 3 = 死亡):最近 3 秒内打过它的号里最后出手的那个记一次击杀。
/// azalea 只给自己的号挂 Dead 标记,别的实体死了看不出来,只能听这个事件。
/// 同一只怪死了附近每个号都会收到一次,先认领的把打击记录删掉,后面的就找不到了,不会重复计
pub fn count_kills(
    tick: Res<TickCount>,
    mut events: MessageReader<ReceiveGamePacketEvent>,
    indexes: Query<&EntityIdIndex, With<LocalEntity>>,
    mut bots: Query<(&BotSettings, &mut CombatState), With<LocalEntity>>,
    shared: Res<Shared>,
) {
    for event in events.read() {
        let ClientboundGamePacket::EntityEvent(p) = event.packet.as_ref() else {
            continue;
        };
        if p.event_id != 3 {
            continue;
        }
        let Ok(index) = indexes.get(event.entity) else { continue };
        let Some(mob) = index.get_by_minecraft_entity(p.entity_id) else {
            continue;
        };
        let mut owners: Vec<(&BotSettings, Mut<CombatState>)> = bots.iter_mut().collect();
        let killer = owners
            .iter()
            .enumerate()
            .filter_map(|(i, (_, state))| state.hits.get(&mob).map(|(t, _)| (*t, i)))
            .filter(|(t, _)| tick.0.saturating_sub(*t) < 60)
            .max_by_key(|(t, _)| *t);
        let Some((_, i)) = killer else { continue };
        let (settings, state) = &mut owners[i];
        let Some((_, kind)) = state.hits.remove(&mob) else { continue };
        state.recent_kills.push(Instant::now());
        shared.stats_mut(&settings.name, |s| s.add_kill(&kind));
    }
}

/// 追怪的一步:攻击距离里有怪就站住打,没有就走到中心点半径内最近的怪旁边,半径里没怪了走回中心。
/// 走路交给 azalea 的寻路(不挖方块),转头只在出手时转,走路时的朝向归寻路管。
/// 返回 true 表示这一 tick 刚喊停,脚下还在走,这一 tick 先别转头出手
#[allow(clippy::too_many_arguments)]
fn chase_step(
    bot: Entity,
    state: &mut CombatState,
    pos: Vec3,
    anchor: Option<Vec3>,
    nearest: Option<(Vec3, f64)>,
    any_in_reach: bool,
    now: u64,
    gotos: &mut MessageWriter<GotoEvent>,
    stops: &mut MessageWriter<StopPathfindingEvent>,
) -> bool {
    let Some(center) = anchor else {
        // 没开追怪(或者刚关掉):还在走就停下
        stop_chase(bot, state, false, stops);
        return false;
    };
    if any_in_reach {
        let was_walking = state.chasing;
        stop_chase(bot, state, true, stops);
        return was_walking;
    }
    let (goal, near) = match nearest {
        Some((p, _)) => (p, 1.5),
        None if pos.distance_to(center) > 1.5 => (center, 1.0),
        None => {
            stop_chase(bot, state, false, stops);
            return false;
        }
    };
    // 寻路要算一会儿:目标没走开一格、或者刚下过指令不到半秒,就不重下
    let stale = state
        .chase_goal
        .is_none_or(|(t, g)| g.distance_to(goal) >= 1.0 && now.saturating_sub(t) >= 10);
    if stale {
        gotos.write(GotoEvent::new(
            bot,
            RadiusGoal::new(goal, near),
            PathfinderOpts::new().allow_mining(false),
        ));
        state.chase_goal = Some((now, goal));
    }
    state.chasing = true;
    state.chase_back = nearest.is_none();
    false
}

/// 停下寻路。force = 马上停(要转头出手);否则走完当前这一步再停
pub fn stop_chase(bot: Entity, state: &mut CombatState, force: bool, stops: &mut MessageWriter<StopPathfindingEvent>) {
    if !state.chasing {
        return;
    }
    stops.write(StopPathfindingEvent { entity: bot, force });
    state.chasing = false;
    state.chase_goal = None;
}

/// 记下服务器发来的攻击速度和攻击距离。azalea 收到属性包什么都不做(它自带的蓄力一直按默认的 4 算,攻击距离也不管),只能自己读
pub fn read_attributes(
    mut events: MessageReader<ReceiveGamePacketEvent>,
    mut bots: Query<(&MinecraftEntityId, &mut CombatState), With<LocalEntity>>,
) {
    for event in events.read() {
        let ClientboundGamePacket::UpdateAttributes(p) = event.packet.as_ref() else {
            continue;
        };
        let Ok((own_id, mut state)) = bots.get_mut(event.entity) else {
            continue;
        };
        if p.entity_id != *own_id {
            continue;
        }
        // 一个属性包里可能只有其中一项,有哪项更新哪项
        if let Some(snap) = p.values.iter().find(|v| v.attribute == Attribute::AttackSpeed) {
            let speed = attribute_value(snap.base, &snap.modifiers).clamp(0.0, 1024.0);
            if state.attack_speed != Some(speed) {
                debug!("攻击速度 {speed:.2},蓄满 {:.1} tick", 20.0 / speed.max(0.01));
            }
            state.attack_speed = Some(speed);
        }
        if let Some(snap) = p.values.iter().find(|v| v.attribute == Attribute::EntityInteractionRange) {
            let reach = attribute_value(snap.base, &snap.modifiers).clamp(0.0, 64.0);
            if state.reach_limit != Some(reach) {
                debug!("攻击距离 {reach:.2}");
            }
            state.reach_limit = Some(reach);
        }
    }
}

/// 原版的属性算法:先加固定值,再按基础值加倍数,最后整体乘
fn attribute_value(base: f64, modifiers: &[AttributeModifier]) -> f64 {
    let sum = |op: AttributeModifierOperation| modifiers.iter().filter(move |m| m.operation == op).map(|m| m.amount);
    let value = base + sum(AttributeModifierOperation::AddValue).sum::<f64>();
    let total = value + value * sum(AttributeModifierOperation::AddMultipliedBase).sum::<f64>();
    sum(AttributeModifierOperation::AddMultipliedTotal).fold(total, |t, a| t * (1.0 + a))
}

/// 打过的记录别一直攒着:超过 5 秒的清掉
pub fn prune_hits(tick: Res<TickCount>, mut bots: Query<&mut CombatState, With<LocalEntity>>) {
    if !tick.0.is_multiple_of(20) {
        return;
    }
    for mut state in &mut bots {
        let now = tick.0;
        state.hits.retain(|_, (t, _)| now.saturating_sub(*t) < 100);
        state.prev_reach.retain(|_, (t, _)| now.saturating_sub(*t) < 100);
        state.recent_kills.retain(|t| t.elapsed() < Duration::from_secs(60));
    }
}

/// 视线从 eye 射向 aim,和碰撞箱的交点离眼睛多远;眼睛在箱子里返回 0
fn reach_along(bbox: &Aabb, eye: Vec3, aim: Vec3) -> Option<f64> {
    if bbox.contains(eye) {
        return Some(0.0);
    }
    let dir = (aim - eye).normalize();
    let far = eye + dir * 8.0;
    bbox.clip(eye, far).map(|hit| hit.distance_to(eye))
}

/// 原版准星取目标:视线被方块轮廓挡住就打不到。碰撞箱中心、头、脚三个点,返回第一个视线通的(就瞄它);都被挡住返回 None
fn visible_point(chunks: &azalea::world::ChunkStorage, eye: Vec3, bbox: &Aabb) -> Option<Vec3> {
    let c = bbox.get_center();
    let points = [c, Vec3::new(c.x, bbox.max.y - 0.05, c.z), Vec3::new(c.x, bbox.min.y + 0.05, c.z)];
    points.into_iter().find(|&p| {
        let hit = clip(
            chunks,
            ClipContext {
                from: eye,
                to: p,
                block_shape_type: BlockShapeType::Outline,
                fluid_pick_type: FluidPickType::None,
            },
        );
        hit.miss || hit.location.distance_to(eye) >= p.distance_to(eye) - 1e-3
    })
}

/// 当前视角转到目标要转多少度
fn angle_to(look: &LookDirection, eye: Vec3, aim: Vec3) -> f64 {
    let want = direction_looking_at(eye, aim);
    let dy = ((want.y_rot() - look.y_rot()).rem_euclid(360.0) + 540.0) % 360.0 - 180.0;
    let dx = want.x_rot() - look.x_rot();
    ((dy * dy + dx * dx) as f64).sqrt()
}
