//! 排查用:每 5 秒把每个号身上和"能不能用物品、能不能动"有关的组件打一行(debug 级别,平时不输出)。
//! 用法:环境变量 AFK_LOG=info,eternity_bot::features::debug=debug

use azalea::{
    ecs::prelude::*,
    entity::{Dead, HasClientLoaded, InLoadedChunk, LocalEntity, LookDirection, Position},
    interact::{StartUseItemQueued, pick::HitResultComponent},
};

use crate::runtime::{BotSettings, TickCount};

#[allow(clippy::type_complexity)]
pub fn dump_components(
    tick: Res<TickCount>,
    bots: Query<
        (
            &BotSettings,
            Option<&Position>,
            Option<&LookDirection>,
            Has<HitResultComponent>,
            Has<StartUseItemQueued>,
            Has<InLoadedChunk>,
            Has<HasClientLoaded>,
            Has<Dead>,
        ),
        With<LocalEntity>,
    >,
) {
    if !tick.0.is_multiple_of(100) || !tracing::enabled!(tracing::Level::DEBUG) {
        return;
    }
    for (s, pos, look, hit, queued, loaded_chunk, client_loaded, dead) in &bots {
        tracing::debug!(
            "[{}] 位置 {:?} 视角 {:?} 准星结果 {hit} 排队的使用 {queued} 区块已加载 {loaded_chunk} 已发加载包 {client_loaded} 死亡 {dead}",
            s.name,
            pos.map(|p| (p.x as i32, p.y as i32, p.z as i32)),
            look.map(|l| (l.y_rot() as i32, l.x_rot() as i32)),
        );
    }
}
