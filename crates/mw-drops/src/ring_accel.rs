//! 弯曲环面格子与直角参考系之间的无接触加速度换算。
//!
//! 环空间里的掉落物坐标是展开后的格子坐标 `(u 沿环, h 离地高度, s 绕截面)`；
//! 计算离心、欧拉与科里奥利项前必须先还原到以环心为原点的物理直角坐标，
//! 推进一步后再投回格子坐标换算成等价加速度。

use crate::env::DropEnv;
use mw_physics::{frame_accel, project_to_grid, restore_ring_state};
use mw_space::{Grid, Mover};

/// 无接触加速度，按掉落物所在格子换算（格子单位/秒²）。
///
/// 非环面格子或非法步长直接走 `mw_physics::frame_accel`，保持与直格舱及普通世界完全一致。
#[must_use]
pub(crate) fn accel_in(env: &DropEnv, pos: [f64; 3], vel: [f64; 3], dt: f64) -> [f64; 3] {
    let fallback = || frame_accel(&env.frame, pos, vel);
    let Some(grid @ Grid::Ring(_)) = env.grid else {
        return fallback();
    };
    if !dt.is_finite() || dt <= 0.0 {
        return fallback();
    }
    let phys = restore_ring_state(
        &grid,
        Mover {
            at: pos,
            velocity: vel,
        },
    );
    let a = frame_accel(&env.frame, phys.pos_local, phys.vel_local);
    let v1 = [
        phys.vel_local[0] + a[0] * dt,
        phys.vel_local[1] + a[1] * dt,
        phys.vel_local[2] + a[2] * dt,
    ];
    let p1 = [
        phys.pos_local[0] + v1[0] * dt,
        phys.pos_local[1] + v1[1] * dt,
        phys.pos_local[2] + v1[2] * dt,
    ];
    let next = project_to_grid(&grid, p1, v1);
    let out = [
        (next.velocity[0] - vel[0]) / dt,
        (next.velocity[1] - vel[1]) / dt,
        (next.velocity[2] - vel[2]) / dt,
    ];
    if out.iter().all(|v| v.is_finite()) {
        out
    } else {
        fallback()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_physics::{FrameSample, FIXED_DT};

    #[test]
    fn straight_and_none_grid_match_frame_accel_exactly() {
        let sample = FrameSample {
            time_ms: 100,
            origin: [1.0, 2.0, 3.0],
            gravity_local: [0.0, -20.0, 0.0],
            origin_accel_local: [2.5, -1.0, 0.75],
            spin_local: [0.0, 0.0, 0.3],
            spin_accel_local: [0.0, 0.0, 0.05],
        };
        let pos = [4.25, 1.5, -2.0];
        let vel = [1.2, -0.4, 0.3];
        let want = frame_accel(&sample, pos, vel);
        assert_eq!(accel_in(&DropEnv::vacuum(sample), pos, vel, FIXED_DT), want);
        assert_eq!(
            accel_in(
                &DropEnv::vacuum(sample).with_grid(Grid::Straight),
                pos,
                vel,
                FIXED_DT
            ),
            want
        );
    }
}
