//! `mw-space` / `mw-ring` 适配器：弯曲环面真实半径/基底还原与可逆进出舱换算。
//!
//! 计算惯性项时必须使用空间内的物理直角坐标与正交基底，不得把展开后的格子坐标直接当作半径。
use crate::frame::{frame_sample_from_pose, integrate_step_local};
use crate::math::dot;
use crate::types::FrameSample;
use mw_space::{Grid, Mover, Placed};

/// 还原后的空间内物理直角状态（原点在空间/环心）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RingPhysicalState {
    /// 空间内真实物理位置（格），弯曲环面已还原真实半径。
    pub pos_local: [f64; 3],
    /// 空间内相对表面的物理速度（格/秒），已转至随体直角基底。
    pub vel_local: [f64; 3],
    /// 采样点处的局部正交右手基底 `[along, up, around]`。
    pub axes: [[f64; 3]; 3],
}

/// 将格子坐标与局部轴速度还原为空间内的物理直角位置、速度和正交基底。
#[must_use]
pub fn restore_ring_state(grid: &Grid, mover: Mover) -> RingPhysicalState {
    let pos_local = grid.bend(mover.at);
    let axes = grid.axes(mover.at);
    let vel_local = [0, 1, 2].map(|c| {
        axes[0][c] * mover.velocity[0]
            + axes[1][c] * mover.velocity[1]
            + axes[2][c] * mover.velocity[2]
    });
    RingPhysicalState {
        pos_local,
        vel_local,
        axes,
    }
}

/// 将空间内的物理直角位置和相对速度投回格子坐标与当地轴速度。
#[must_use]
pub fn project_to_grid(grid: &Grid, pos_local: [f64; 3], vel_local: [f64; 3]) -> Mover {
    let at = grid.unbend(pos_local);
    let axes = grid.axes(at);
    Mover {
        at,
        velocity: axes.map(|axis| dot(axis, vel_local)),
    }
}

/// 从外层进入附着空间，扣除一次 `Pose::surface_velocity`；与 [`leave_frame`] 互逆。
#[must_use]
pub fn enter_frame(placed: &Placed, outer: Mover) -> Mover {
    placed.enter(outer)
}

/// 从附着空间回到外层，叠加一次 `Pose::surface_velocity`；与 [`enter_frame`] 互逆。
#[must_use]
pub fn leave_frame(placed: &Placed, local: Mover) -> Mover {
    placed.leave(local)
}

/// 基于 [`Placed`] 姿态构建随体正交系 [`FrameSample`]。
#[must_use]
pub fn frame_sample_for_placed(
    time_ms: u64,
    placed: &Placed,
    gravity_outer: [f64; 3],
    origin_accel_outer: [f64; 3],
    spin_accel_outer: [f64; 3],
) -> FrameSample {
    frame_sample_from_pose(
        time_ms,
        &placed.pose,
        gravity_outer,
        origin_accel_outer,
        spin_accel_outer,
    )
}

/// 在附着空间内推进一个物理步：先还原物理半径与直角基底，积分后再映回格子坐标。
pub fn step_in_placed_frame(placed: &Placed, sample: &FrameSample, mover: &mut Mover, dt: f64) {
    let mut phys = restore_ring_state(&placed.grid, *mover);
    integrate_step_local(sample, &mut phys.pos_local, &mut phys.vel_local, dt);
    *mover = project_to_grid(&placed.grid, phys.pos_local, phys.vel_local);
}
