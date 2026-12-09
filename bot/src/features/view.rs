//! 把 ECS 里每个号的状态抄进 Shared 给界面看:每 10 tick 一次;地形图只给界面正在看的那个号画,每 40 tick 一次。

use std::time::{Duration, Instant};

use azalea::prelude::bevy_ecs;
use azalea::{
    BlockPos,
    block::BlockState,
    ecs::prelude::*,
    entity::{
        Dead, EntityKindComponent, LoadedBy, LocalEntity, LookDirection, Position,
        inventory::Inventory,
        metadata::{AbstractMonster, Health, ItemItem, Player},
    },
    local_player::{Experience, Hunger, TabList, WorldHolder},
    packet::game::ReceiveGamePacketEvent,
    player::GameProfileComponent,
    protocol::packets::game::ClientboundGamePacket,
    registry::builtin::BlockKind,
    world::WorldName,
};

use crate::{
    config::Mode,
    features::fishing::FishState,
    items::{self, SLOT_COUNT},
    runtime::{Alerts, BotSettings, CombatState, EatState, Session, TickCount},
    state::{MapDot, MapView, MenuView, NearPlayer, Shared, SlotView, chat_spans},
};

/// 服务器 TPS 估算:时间包里的游戏刻比墙钟走得快慢
#[derive(Component, Default)]
pub struct TpsMeter {
    last: Option<(u64, Instant)>,
    pub tps: f32,
}

pub fn measure_tps(mut events: MessageReader<ReceiveGamePacketEvent>, mut bots: Query<&mut TpsMeter, With<LocalEntity>>) {
    for event in events.read() {
        let ClientboundGamePacket::SetTime(p) = event.packet.as_ref() else {
            continue;
        };
        let Ok(mut meter) = bots.get_mut(event.entity) else { continue };
        let now = Instant::now();
        if let Some((last_ticks, last_at)) = meter.last {
            let secs = now.duration_since(last_at).as_secs_f32();
            if secs > 0.5 && p.game_time > last_ticks {
                let tps = ((p.game_time - last_ticks) as f32 / secs).min(20.0);
                meter.tps = if meter.tps == 0.0 { tps } else { meter.tps * 0.7 + tps * 0.3 };
            }
        }
        meter.last = Some((p.game_time, now));
    }
}

#[allow(clippy::type_complexity)]
pub fn snapshot(
    tick: Res<TickCount>,
    mut bots: Query<
        (
            Entity,
            &BotSettings,
            Option<&Position>,
            Option<&WorldName>,
            Option<&LookDirection>,
            Option<&Health>,
            Option<&Hunger>,
            Option<&Experience>,
            Option<&Inventory>,
            Option<&TabList>,
            (
                &CombatState,
                &FishState,
                &EatState,
                &mut Session,
                &mut Alerts,
                &TpsMeter,
                Option<&GameProfileComponent>,
            ),
        ),
        With<LocalEntity>,
    >,
    // 自己这边别的号也算附近的玩家(它们也是本地实体),只排除这个号自己(按 uuid)
    players: Query<(&Position, &WorldName, &GameProfileComponent, Option<&LoadedBy>), With<Player>>,
    monsters: Query<(&Position, &WorldName, &LoadedBy), (With<AbstractMonster>, Without<Dead>, Without<LocalEntity>)>,
    shared: Res<Shared>,
) {
    if !tick.0.is_multiple_of(10) {
        return;
    }
    for (bot, settings, pos, world, look, health, hunger, xp, inv, tab, (combat, fish, eat, mut session, mut alerts, tps, profile)) in
        &mut bots
    {
        if settings.is_retired() {
            continue;
        }
        let in_game = pos.is_some() && hunger.is_some();
        // 在线时长:每次快照把这段时间累计进统计
        let elapsed = session.last_online_tick.elapsed();
        session.last_online_tick = Instant::now();
        if in_game && elapsed < Duration::from_secs(5) {
            shared.stats_mut(&settings.name, |s| s.add_online(elapsed.as_secs_f64().round() as u64));
        }

        let cfg = settings.cfg();
        let (kills, attacks, catches) = shared.stats_mut(&settings.name, |s| (s.total_kills(), s.attacks, s.total_catches()));
        let warnings = alerts.current();

        let me = pos.map(|p| **p);
        let near_players: Vec<NearPlayer> = match (me, world) {
            (Some(me), Some(w)) => players
                .iter()
                .filter(|(_, pw, prof, by)| {
                    *pw == w && by.is_none_or(|b| b.contains(&bot)) && profile.is_none_or(|own| own.0.uuid != prof.0.uuid)
                })
                .filter_map(|(p, _, prof, _)| {
                    let d = **p - me;
                    let dist = (d.x * d.x + d.z * d.z).sqrt();
                    (dist < 96.0).then(|| NearPlayer {
                        name: prof.0.name.clone(),
                        distance: ((d.x * d.x + d.y * d.y + d.z * d.z).sqrt()) as f32,
                        bearing: (d.x.atan2(-d.z).to_degrees() as f32).rem_euclid(360.0),
                    })
                })
                .collect(),
            _ => Vec::new(),
        };
        let mobs_near = match (me, world) {
            (Some(me), Some(w)) => monsters
                .iter()
                .filter(|(p, pw, by)| *pw == w && by.contains(&bot) && p.distance_to(me) < 16.0)
                .count() as u32,
            _ => 0,
        };
        let ping = tab
            .and_then(|t| profile.and_then(|own| t.get(&own.0.uuid)))
            .map(|i| i.latency)
            .unwrap_or(0);

        let activity = if !in_game {
            String::new()
        } else if eat.busy() {
            "正在吃东西".into()
        } else if let Some(title) = inv.and_then(|i| i.container_menu_title.as_ref()) {
            // 开着界面的时候挂机都停着,提醒去点掉或关掉
            format!("开着界面「{title}」,刷怪钓鱼暂停")
        } else {
            match cfg.mode {
                Mode::Idle => "挂机中".into(),
                Mode::Farm if combat.chasing && combat.chase_back => "附近没怪,走回中心".into(),
                Mode::Farm if combat.chasing => "追着怪走".into(),
                Mode::Farm if combat.target_name.is_empty() => "等怪过来".into(),
                Mode::Farm => format!("正在攻击 {}", combat.target_name),
                Mode::Fish => fish.describe(),
            }
        };

        shared.view_mut(&settings.name, |v| {
            v.mode = format!("{:?}", cfg.mode).to_lowercase();
            v.activity = activity;
            v.warnings = warnings;
            v.kills = kills;
            v.attacks = attacks;
            v.catches = catches;
            v.kills_per_min = combat.recent_kills.len() as f32;
            v.attack_range = combat.attack_range(cfg.combat.range_margin) as f32;
            // 这次上线以来的渔获 ÷ 在线时长,刚上线不到一分钟不算(数太飘)
            let base = *session.catches_base.get_or_insert(catches);
            let hours = session.since.elapsed().as_secs_f32() / 3600.0;
            v.catches_per_hour = if hours > 1.0 / 60.0 {
                catches.saturating_sub(base) as f32 / hours
            } else {
                0.0
            };
            if !in_game {
                return;
            }
            v.online_secs = session.since.elapsed().as_secs();
            v.pos = me.map(|p| [p.x, p.y, p.z]);
            v.world = world.map(|w| items::strip_ns(&w.0.to_string()).to_owned()).unwrap_or_default();
            if let Some(l) = look {
                v.yaw = l.y_rot();
                v.pitch = l.x_rot();
            }
            v.health = health.map(|h| h.0).unwrap_or(0.0);
            if v.health > session.max_health {
                session.max_health = v.health;
            }
            v.max_health = session.max_health;
            v.food = hunger.map(|h| h.food).unwrap_or(0);
            if let Some(xp) = xp {
                v.xp_level = xp.level;
                v.xp_progress = xp.progress;
            }
            if let Some(inv) = inv {
                v.held_slot = inv.selected_hotbar_slot;
                let slots = inv.inventory_menu.slots();
                v.inventory = slots.iter().take(SLOT_COUNT).map(slot_view).collect();
                v.menu = menu_view(inv);
            }
            v.players_near = near_players;
            v.mobs_near = mobs_near;
            v.ping = ping;
            v.tps = tps.tps;
        });
    }
}

fn slot_view(stack: &azalea_inventory::ItemStack) -> SlotView {
    if stack.is_empty() {
        return SlotView::default();
    }
    let (durability, max_durability) = items::durability(stack).unwrap_or((0, 0));
    SlotView {
        id: items::item_id(stack),
        count: stack.count(),
        durability,
        max_durability,
        name: items::custom_name(stack),
        enchanted: items::is_enchanted(stack),
        name_spans: items::name_spans(stack),
        lore: items::lore(stack),
    }
}

/// 服务器打开的界面:标题、全部格子、自己背包从第几格开始、鼠标上拿着的
fn menu_view(inv: &Inventory) -> Option<MenuView> {
    let menu = inv.container_menu.as_ref()?;
    let slots: Vec<SlotView> = menu.slots().iter().map(slot_view).collect();
    let player_start = *menu.player_slots_range().start();
    // 界面部分的列数:9 的倍数按箱子排,5 格是漏斗,9 格以下的方阵(发射器、合成器)按 3 列
    let cols = match player_start {
        n if n % 9 == 0 => 9,
        5 => 5,
        _ => 3,
    };
    Some(MenuView {
        id: inv.id,
        title: inv.container_menu_title.as_ref().map(chat_spans).unwrap_or_default(),
        slots,
        player_start,
        cols,
        carried: slot_view(&inv.carried),
    })
}

/// 地形图边长(格)
const MAP_SIZE: i32 = 64;

#[allow(clippy::type_complexity)]
pub fn draw_map(
    tick: Res<TickCount>,
    bots: Query<(Entity, &BotSettings, &Position, &WorldName, &WorldHolder, &LookDirection), With<LocalEntity>>,
    entities: Query<
        (
            &Position,
            &WorldName,
            &EntityKindComponent,
            &LoadedBy,
            Option<&GameProfileComponent>,
            Option<&ItemItem>,
        ),
        (Without<LocalEntity>, Without<Dead>),
    >,
    shared: Res<Shared>,
) {
    if !tick.0.is_multiple_of(40) {
        return;
    }
    let Some(wanted) = shared.map_target.read().clone() else { return };
    for (bot, settings, pos, world_name, holder, look) in &bots {
        if !settings.name.eq_ignore_ascii_case(&wanted) {
            continue;
        }
        let world = holder.shared.read();
        let cx = pos.x.floor() as i32;
        let cz = pos.z.floor() as i32;
        let cy = pos.y.floor() as i32;
        let half = MAP_SIZE / 2;
        let mut colors = Vec::with_capacity((MAP_SIZE * MAP_SIZE) as usize);
        let mut heights = Vec::with_capacity((MAP_SIZE * MAP_SIZE) as usize);
        for dz in -half..half {
            for dx in -half..half {
                let (color, h) = top_block(&world.chunks, cx + dx, cy, cz + dz);
                colors.push(color);
                heights.push(h);
            }
        }
        let mut dots = Vec::new();
        for (p, w, kind, by, profile, item) in &entities {
            if w != world_name || !by.contains(&bot) {
                continue;
            }
            let dx = (p.x - pos.x) as f32;
            let dz = (p.z - pos.z) as f32;
            if dx.abs() > half as f32 || dz.abs() > half as f32 {
                continue;
            }
            let id = items::strip_ns(kind.0.to_str()).to_owned();
            let (kind, label) = if let Some(profile) = profile {
                ("player", profile.0.name.clone())
            } else if let Some(item) = item {
                ("item", items::item_id(&item.0))
            } else {
                ("mob", id)
            };
            dots.push(MapDot { dx, dz, kind, label });
        }
        shared.maps.write().insert(
            settings.name.to_lowercase(),
            MapView {
                size: MAP_SIZE as u32,
                center: [cx, cz],
                colors,
                heights,
                dots,
                yaw: look.y_rot(),
            },
        );
    }
}

/// 从号的高度往上 20 格开始往下找第一个看得见的方块(最多往下 48 格)
fn top_block(chunks: &azalea::world::ChunkStorage, x: i32, y: i32, z: i32) -> (i32, i16) {
    for dy in (-48..=20).rev() {
        let Some(state) = chunks.get_block_state(BlockPos::new(x, y + dy, z)) else {
            return (-1, 0);
        };
        if state.is_air() {
            continue;
        }
        let Some(color) = block_color(state) else { continue };
        return (color, dy as i16);
    }
    (0x101010, -48)
}

/// 方块的大致颜色(按名字归类,够画个俯视图)。返回 None 的当透明继续往下找
fn block_color(state: BlockState) -> Option<i32> {
    let kind = BlockKind::from(state);
    let id = items::strip_ns(kind.to_str());
    if matches!(
        id,
        "short_grass" | "tall_grass" | "fern" | "large_fern" | "light" | "barrier" | "structure_void"
    ) || id.ends_with("_button")
        || id.ends_with("torch")
        || id.contains("pressure_plate")
        || id == "rail"
        || id.ends_with("_rail")
        || id == "redstone_wire"
        || id.ends_with("_sign")
    {
        return None;
    }
    let c = if id == "water" || id.contains("kelp") || id.contains("seagrass") || id == "bubble_column" {
        0x3f76e4
    } else if id == "lava" || id == "magma_block" {
        0xd96415
    } else if id == "grass_block" || id.contains("moss") {
        0x7cbd6b
    } else if id.contains("leaves") || id == "vine" || id.contains("azalea") {
        0x4a8f3a
    } else if id.contains("sand") && !id.contains("stone") || id == "suspicious_sand" {
        0xdbd3a0
    } else if id.contains("sandstone") {
        0xd8cb9b
    } else if id == "snow" || id == "snow_block" || id == "powder_snow" {
        0xf5f8ff
    } else if id.contains("ice") {
        0xa0bff5
    } else if id.contains("dirt") || id == "farmland" || id == "mud" || id == "rooted_dirt" || id == "podzol" {
        0x8a6142
    } else if id.contains("_log") || id.contains("_wood") || id.contains("planks") || id.contains("stem") || id.contains("hyphae") {
        0x9c7a4c
    } else if id.contains("netherrack") || id.contains("nether_brick") || id.contains("crimson") {
        0x7a2e2e
    } else if id.contains("warped") {
        0x2b7a72
    } else if id.contains("soul") {
        0x5b4636
    } else if id.contains("end_stone") || id.contains("purpur") {
        0xe0d9a0
    } else if id.contains("deepslate") || id.contains("blackstone") || id.contains("basalt") || id == "obsidian" || id == "bedrock" {
        0x4b4b52
    } else if id.contains("stone") || id.contains("cobble") || id.contains("andesite") || id.contains("tuff") || id.contains("gravel") {
        0x8a8a8a
    } else if id.contains("granite") {
        0x9a6c58
    } else if id.contains("diorite") || id.contains("quartz") || id.contains("calcite") {
        0xd8d6cf
    } else if id.contains("terracotta") || id.contains("clay") {
        0xa06a52
    } else if id.contains("glass") {
        0xc0e0e8
    } else if id.contains("wool") || id.contains("concrete") || id.contains("carpet") {
        color_word(id).unwrap_or(0xcccccc)
    } else if id.contains("ore") {
        0x9a9a9a
    } else if id.contains("chest") || id.contains("barrel") || id == "crafting_table" {
        0xa07a3c
    } else if id.contains("hopper") || id.contains("iron") || id.contains("anvil") {
        0x5a5a5a
    } else {
        color_word(id).unwrap_or(0x9a9a8a)
    };
    Some(c)
}

fn color_word(id: &str) -> Option<i32> {
    const COLORS: &[(&str, i32)] = &[
        ("white", 0xe9ecec),
        ("light_gray", 0x8e8e86),
        ("gray", 0x3e4447),
        ("black", 0x141519),
        ("brown", 0x724728),
        ("red", 0xa12722),
        ("orange", 0xf07613),
        ("yellow", 0xf8c527),
        ("lime", 0x70b919),
        ("green", 0x546d1b),
        ("cyan", 0x158991),
        ("light_blue", 0x3aafd9),
        ("blue", 0x35399d),
        ("purple", 0x7b2fbe),
        ("magenta", 0xbd44b3),
        ("pink", 0xed8dac),
    ];
    COLORS.iter().find(|(w, _)| id.starts_with(w)).map(|(_, c)| *c)
}
