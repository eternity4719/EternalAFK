//! 弓、弩的弹道:要射中一个点该往上抬多少,整条弹道上有没有方块挡着。
//!
//! 照原版箭(AbstractArrow.tick)的算法:从眼睛下方 0.1 格出来,每 tick 先按速度挪,再乘 0.99 的阻力、减 0.05 的重力;
//! 拉满的弓出手速度 3 格/tick,弩 3.15。原版出手还有一点随机散布(约 ±1°),怪的碰撞箱外扩 0.3 算命中,二十几格内够用。

use azalea::{
    Vec3,
    bot::direction_looking_at,
    entity::LookDirection,
    physics::clip::{BlockShapeType, ClipContext, FluidPickType, clip},
    world::ChunkStorage,
};

/// 拉满的弓,箭出手速度(格/tick)
pub const BOW_SPEED: f64 = 3.0;
/// 弩射箭的出手速度
pub const CROSSBOW_SPEED: f64 = 3.15;
/// 弓拉满要 20 tick,多等 1 tick 抵服务器那边的时差(没拉满伤害低、箭术经验也少)
pub const BOW_FULL_TICKS: u64 = 21;
/// 弩装填:原版 25 tick(快速装填每级少 5),按最慢的算再多等 2 tick,装好了多拉着也没事
pub const CROSSBOW_LOAD_TICKS: u64 = 27;

/// 箭最多模拟这么多 tick(3 格/tick 的速度,够飞到六七十格外)
const MAX_FLIGHT_TICKS: usize = 60;

/// 射中 target 要的朝向。射不到(太远、要抬得太高)或者弹道上有方块挡着,返回 None
pub fn aim(chunks: &ChunkStorage, eye: Vec3, target: Vec3, speed: f64) -> Option<LookDirection> {
    let start = Vec3::new(eye.x, eye.y - 0.1, eye.z);
    let flat = ((target.x - start.x).powi(2) + (target.z - start.z).powi(2)).sqrt();
    let pitch = pitch_for(flat, target.y - start.y, speed)?;
    let yaw = direction_looking_at(start, target).y_rot();
    let look = LookDirection::new(yaw, -(pitch.to_degrees() as f32));
    clear_path(chunks, start, look, speed, flat).then_some(look)
}

/// 水平飞 flat 格、落点比出手点高 rise 格要抬多少(弧度,往上为正),射不到返回 None。
/// 低弹道里,同样的水平距离,抬得越高落点越高:二分找落点正好在目标高度的仰角(-70° ~ 40°)。
/// 飞不到那么远(往下射得太陡,箭先落地了)也算「太低」
fn pitch_for(flat: f64, rise: f64, speed: f64) -> Option<f64> {
    let (mut lo, mut hi) = (-70f64.to_radians(), 40f64.to_radians());
    let too_low = |pitch: f64| height_at(pitch, flat, speed).is_none_or(|h| h < rise);
    if !too_low(lo) || too_low(hi) {
        return None;
    }
    for _ in 0..30 {
        let mid = (lo + hi) / 2.0;
        if too_low(mid) {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Some((lo + hi) / 2.0)
}

/// 仰角 pitch(弧度,往上为正)射出去,飞到水平距离 flat 时比出手点高多少;飞不到返回 None
fn height_at(pitch: f64, flat: f64, speed: f64) -> Option<f64> {
    let (mut x, mut y) = (0.0, 0.0);
    let (mut vx, mut vy) = (speed * pitch.cos(), speed * pitch.sin());
    for _ in 0..MAX_FLIGHT_TICKS {
        let (nx, ny) = (x + vx, y + vy);
        if nx >= flat {
            let t = (flat - x) / (nx - x);
            return Some(y + (ny - y) * t);
        }
        (x, y) = (nx, ny);
        vx *= 0.99;
        vy = vy * 0.99 - 0.05;
    }
    None
}

/// 按原版箭的走法一 tick 一段地挪,每一段都用方块的碰撞形状检查(箭撞的是碰撞箱,不是外轮廓),
/// 飞到离目标 0.3 格之前都没撞上才算通
fn clear_path(chunks: &ChunkStorage, start: Vec3, look: LookDirection, speed: f64, flat: f64) -> bool {
    let (yaw, pitch) = ((look.y_rot() as f64).to_radians(), (look.x_rot() as f64).to_radians());
    let dir = Vec3::new(-yaw.sin() * pitch.cos(), -pitch.sin(), yaw.cos() * pitch.cos());
    let mut pos = start;
    let mut vel = Vec3::new(dir.x * speed, dir.y * speed, dir.z * speed);
    let stop_at = (flat - 0.3).max(0.0);
    let flat_from_start = |p: Vec3| ((p.x - start.x).powi(2) + (p.z - start.z).powi(2)).sqrt();
    for _ in 0..MAX_FLIGHT_TICKS {
        let next = Vec3::new(pos.x + vel.x, pos.y + vel.y, pos.z + vel.z);
        let (before, after) = (flat_from_start(pos), flat_from_start(next));
        // 最后一段只查到离目标 0.3 格的地方(再往前就是怪自己了)
        let last = after >= stop_at;
        let end = if last {
            let t = ((stop_at - before) / (after - before).max(1e-6)).clamp(0.0, 1.0);
            Vec3::new(
                pos.x + (next.x - pos.x) * t,
                pos.y + (next.y - pos.y) * t,
                pos.z + (next.z - pos.z) * t,
            )
        } else {
            next
        };
        let hit = clip(
            chunks,
            ClipContext {
                from: pos,
                to: end,
                block_shape_type: BlockShapeType::Collider,
                fluid_pick_type: FluidPickType::None,
            },
        );
        if !hit.miss {
            return false;
        }
        if last {
            return true;
        }
        pos = next;
        vel = Vec3::new(vel.x * 0.99, vel.y * 0.99 - 0.05, vel.z * 0.99);
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_shot_drops_a_little() {
        // 拉满的弓平射 20 格,落点比出手点低一点点(不到 1 格)
        let h = height_at(0.0, 20.0, BOW_SPEED).unwrap();
        assert!((-1.5..0.0).contains(&h), "{h}");
        // 抬高一点就能打到同高的目标
        assert!(height_at(3f64.to_radians(), 20.0, BOW_SPEED).unwrap() > 0.0);
        // 太远射不到
        assert!(height_at(0.0, 500.0, BOW_SPEED).is_none());
    }

    #[test]
    fn far_target_still_found() {
        // 50 格外同高的目标:往下 70° 的箭飞不到 50 格,以前把这当成「抬太高」,一箭都不射
        for flat in [8.0, 24.0, 50.0, 60.0] {
            let pitch = pitch_for(flat, 0.0, BOW_SPEED).unwrap();
            let h = height_at(pitch, flat, BOW_SPEED).unwrap();
            assert!(h.abs() < 0.05, "{flat}: {h}");
        }
    }
}
