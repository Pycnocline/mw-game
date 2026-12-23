//! 一座大环怎么摆、怎么转，单机和服务端共用；以及它在空间附加数据里的写法。
//!
//! 附加数据是一行一项的文本：摆放、转动，以及单机存档时玩家站在它的哪里。
use crate::ring_decode::decode_ring_state;
use crate::ring_save::{encode_ring_state, RingSaveState, SavedRingPlayer};
use mw_motion::{Act, Drive, Rig, Seat, Time};
use mw_physics::{frame_sample_from_rig, FrameSample};
use mw_player::Carried;
use mw_ring::RingShape;
use mw_space::{Grid, Hold, Placed};
use mw_space_store::Space;
use mw_world::BlockPos;

/// 一座大环的摆放和转动。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    /// 环心在世界里的位置和朝向。
    pub seat: Seat,
    /// 绕 [`Ring::AXIS`] 转到哪，按圈计。
    pub drive: Drive,
}

impl Ring {
    /// 大环绕自己的轴转，轴在空间里朝 z。
    pub const AXIS: [f64; 3] = [0.0, 0.0, 1.0];
    /// 靠近甲板就受它的重力（旧版默认阈值，按环形状请用 [`Ring::hold_for`]）。
    pub const HOLD: Hold = Hold::Field {
        enter: mw_ring::FIELD_ENTER,
        leave: mw_ring::FIELD_LEAVE,
    };

    /// 按指定环形状给出进出重力范围的阈值，确保登至 `H_max` 途中不会意外脱离。
    #[must_use]
    pub fn hold_for(shape: RingShape) -> Hold {
        Hold::Field {
            enter: shape.field_enter(),
            leave: shape.field_leave(),
        }
    }

    /// 按指定环形状与地表重力计算额定旋转周期（秒）。
    #[must_use]
    pub fn rated_lap_seconds(shape: RingShape, g_surface: f64) -> f64 {
        shape.rated_period(g_surface)
    }

    /// 按指定环形状与地表重力构造额定匀速旋转驱动。
    #[must_use]
    pub fn rated_drive(shape: RingShape, now_ms: i64, g_surface: f64, reverse: bool) -> Drive {
        let rev_s = shape.rated_rev_per_sec(g_surface);
        let rate = if reverse { -rev_s } else { rev_s };
        Drive::steady(now_ms, 0.0, rate)
    }

    /// 标准大环内甲板半径（格）。
    #[must_use]
    pub fn inner_deck_radius() -> f64 {
        RingShape::standard().inner_deck_radius()
    }

    /// 按指定环形状计算某一刻的姿态与基于解析 `Drive` 导数的随体参考系样本。
    ///
    /// 严禁从渲染插值帧差分角加速度；本方法直接经 `mw_physics::frame_sample_from_rig` 计算。
    #[must_use]
    pub fn frame_sample_for(
        &self,
        shape: RingShape,
        now: Time,
        gravity_outer: [f64; 3],
    ) -> Option<(Placed, FrameSample)> {
        let mut rig = Rig::new();
        let act = Act::Spin(Self::AXIS);
        let id = rig.add(None, self.seat, act, self.drive).ok()?;
        let placed = Placed {
            grid: Grid::Ring(shape),
            pose: rig.pose(id, now)?,
        };
        let sample = frame_sample_from_rig(&rig, id, act, now, gravity_outer).ok()?;
        Some((placed, sample))
    }

    /// 某一刻的形状、姿态以及基于解析 `Drive` 导数的随体参考系样本（标准尺寸）。
    ///
    /// 严禁从渲染插值帧差分角加速度；本方法直接经 `mw_physics::frame_sample_from_rig` 计算。
    #[must_use]
    pub fn frame_sample(
        &self,
        now: Time,
        gravity_outer: [f64; 3],
    ) -> Option<(Placed, FrameSample)> {
        self.frame_sample_for(RingShape::standard(), now, gravity_outer)
    }

    /// 构造从 `from_lap_s` 平滑变速到 `to_lap_s` 的驱动（0 表示静止，负数表示反转）。
    #[must_use]
    pub fn drive_between_periods(
        now_ms: i64,
        from_lap_s: f64,
        to_lap_s: f64,
        over_ms: u32,
    ) -> Drive {
        let rate = |lap: f64| if lap == 0.0 { 0.0 } else { 1.0 / lap };
        Drive::steady(now_ms, 0.0, rate(from_lap_s)).retarget(now_ms, rate(to_lap_s), over_ms)
    }

    /// 按指定环形状计算某一刻的形状和姿态。摆放不是有效的数时返回 `None`。
    #[must_use]
    pub fn placed_for(&self, shape: RingShape, now: Time) -> Option<Placed> {
        let mut rig = Rig::new();
        let act = Act::Spin(Self::AXIS);
        let id = rig.add(None, self.seat, act, self.drive).ok()?;
        Some(Placed {
            grid: Grid::Ring(shape),
            pose: rig.pose(id, now)?,
        })
    }

    /// 某一刻的形状和姿态（标准尺寸）。摆放不是有效的数时返回 `None`。
    #[must_use]
    pub fn placed(&self, now: Time) -> Option<Placed> {
        self.placed_for(RingShape::standard(), now)
    }
}

/// 从附着空间存档的 `wrap` 推导大环形状；无 `wrap` 或尺寸无效时回退标准尺寸。
#[must_use]
pub fn ring_shape_of(space: &Space) -> RingShape {
    let Some(w) = space.wrap() else {
        return RingShape::standard();
    };
    let along = (w.fold(BlockPos::new(-1, 0, 0)).x + 1).max(0) as u32;
    let around = (w.fold(BlockPos::new(0, 0, -1)).z + 1).max(0) as u32;
    RingShape::for_dimensions(along, around).unwrap_or_else(RingShape::standard)
}

/// 写成空间的附加数据（版本 2，保留非零速度与上一帧位置）。
#[must_use]
pub fn encode_ring(ring: &Ring, inside: Option<&Carried>) -> Vec<u8> {
    encode_ring_state(&RingSaveState {
        version: crate::ring_save::RING_NOTE_VERSION,
        ring: *ring,
        time_ms: None,
        dim: None,
        player: inside.copied().map(SavedRingPlayer::from_carried),
        extensions: Vec::new(),
        migrated_from_legacy: false,
        unrecovered_fields: Vec::new(),
    })
}

/// 解出摆放和玩家运动状态（保留非零速度；旧档缺速度时按零迁移）。有缺项、数目不对或不是有限值时返回 `None`。
#[must_use]
pub fn decode_ring(bytes: &[u8]) -> Option<(Ring, Option<Carried>)> {
    let state = decode_ring_state(bytes).ok()?;
    Some((state.ring, state.player.map(|p| p.carried)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Vec3;
    use mw_motion::Quat;
    use mw_player::Look;

    #[test]
    fn notes_round_trip_and_reject_damage() {
        let ring = Ring {
            seat: Seat {
                at: [0.1, 200.0, -3.25],
                turn: Quat::about([0.0, 1.0, 0.0], 0.7),
            },
            drive: Drive::steady(1234, 0.5, 1.0 / 120.0),
        };
        let inside = Carried {
            pos: glam::DVec3::new(3.7, 0.0, 9.1),
            previous: glam::DVec3::new(3.5, 0.1, 9.0),
            vel: Vec3::new(2.5, -1.25, 0.75),
            look: Look {
                yaw: 1.3,
                pitch: -0.4,
            },
        };
        let bytes = encode_ring(&ring, Some(&inside));
        let (back, who) = decode_ring(&bytes).unwrap();
        assert_eq!(back, ring);
        let who = who.unwrap();
        assert_eq!(who.pos, inside.pos);
        assert_eq!(who.previous, inside.previous);
        assert_eq!(who.vel, inside.vel);
        assert_eq!(who.look.yaw, inside.look.yaw);
        assert!(decode_ring(&encode_ring(&ring, None)).unwrap().1.is_none());
        let text = String::from_utf8(bytes).unwrap();
        assert!(decode_ring(text.replace("seat", "sea").as_bytes()).is_none());
        assert!(decode_ring(text.replace("200", "nan").as_bytes()).is_none());
        assert!(decode_ring(text.replace("2.5", "inf").as_bytes()).is_none());
        assert!(decode_ring(text.replace("version 2", "version 99").as_bytes()).is_none());
        assert!(decode_ring(b"").is_none());
    }
}
