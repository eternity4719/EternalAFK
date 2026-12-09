//! 挂机功能:刷怪、钓鱼、生存、自动化、统计、界面快照。

pub mod automation;
pub mod combat;
pub mod debug;
pub mod fishing;
pub mod ranged;
pub mod survival;
pub mod view;
pub mod watch;

use azalea::{
    app::{App, Plugin, Update},
    ecs::prelude::*,
    prelude::GameTick,
};

use crate::runtime::{Alerts, BotSettings, CombatState, EatState, InvWatch, Session, TickCount, count_ticks};

pub struct FeaturesPlugin;

impl Plugin for FeaturesPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<TickCount>()
            .add_systems(
                Update,
                (
                    add_runtime_components,
                    revive_local_player,
                    fishing::track_bobbers,
                    combat::count_kills,
                    combat::read_attributes,
                    view::measure_tps,
                    automation::on_chat,
                    automation::on_death,
                    automation::on_join,
                ),
            )
            .add_systems(
                GameTick,
                (
                    count_ticks,
                    // 出手、用物品都排在这一 tick 的移动包之前发,和原版 handleKeybinds 在 tick 开头处理按键一样
                    (
                        survival::auto_eat,
                        survival::auto_weapon,
                        combat::combat_tick,
                        fishing::fishing_tick,
                    )
                        .chain()
                        .before(azalea::movement::send_position),
                    combat::prune_hits,
                    watch::watch_inventory,
                    automation::automation_tick,
                    survival::quit_on_low_health,
                    view::snapshot,
                    view::draw_map,
                    debug::dump_components,
                )
                    .chain(),
            );
    }
}

/// azalea 的坑:血量归零时延后插入 Dead,重生包在同一帧先把 Dead 摘了,插入随后生效,
/// 重生后 Dead 一直挂着,刷怪钓鱼全按"死了"跳过。自己的号血量回到 0 以上就摘掉
fn revive_local_player(
    mut commands: Commands,
    bots: Query<(Entity, &azalea::entity::metadata::Health), (With<azalea::entity::LocalEntity>, With<azalea::entity::Dead>)>,
) {
    for (bot, health) in &bots {
        if health.0 > 0.0 {
            commands.entity(bot).remove::<azalea::entity::Dead>();
        }
    }
}

/// 号一加进来就挂上各功能的运行状态
fn add_runtime_components(mut commands: Commands, bots: Query<Entity, Added<BotSettings>>) {
    for bot in &bots {
        commands.entity(bot).insert((
            CombatState::default(),
            EatState::default(),
            InvWatch::default(),
            Session::default(),
            Alerts::default(),
            fishing::FishState::default(),
            view::TpsMeter::default(),
            automation::AutoState::default(),
        ));
    }
}
