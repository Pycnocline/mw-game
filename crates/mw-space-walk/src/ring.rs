//! 一座大环怎么摆、怎么转，单机和服务端共用；以及它在空间附加数据里的写法。
//!
//! 附加数据是一行一项的文本：摆放、转动，以及单机存档时玩家站在它的哪里。
use glam::Vec3;
use mw_motion::{Act, Drive, DriveState, Quat, Rig, Seat, Time};
use mw_physics::{frame_sample_from_rig, FrameSample};
use mw_player::{Carried, Look};
use mw_ring::RingShape;
use mw_space::{Grid, Hold, Placed};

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
    /// 靠近甲板就受它的重力。
    pub const HOLD: Hold = Hold::Field {
        enter: mw_ring::FIELD_ENTER,
        leave: mw_ring::FIELD_LEAVE,
    };

    /// 标准大环内甲板半径（格）。`480 / (2π) - 6 ≈ 70.394373`。
    #[must_use]
    pub fn inner_deck_radius() -> f64 {
        let shape = RingShape::standard();
        shape.radius() - shape.rim()
    }

    /// 某一刻的形状、姿态以及基于解析 `Drive` 导数的随体参考系样本。
    ///
    /// 严禁从渲染插值帧差分角加速度；本方法直接经 `mw_physics::frame_sample_from_rig` 计算。
    #[must_use]
    pub fn frame_sample(
        &self,
        now: Time,
        gravity_outer: [f64; 3],
    ) -> Option<(Placed, FrameSample)> {
        let mut rig = Rig::new();
        let act = Act::Spin(Self::AXIS);
        let id = rig.add(None, self.seat, act, self.drive).ok()?;
        let placed = Placed {
            grid: Grid::Ring(RingShape::standard()),
            pose: rig.pose(id, now)?,
        };
        let sample = frame_sample_from_rig(&rig, id, act, now, gravity_outer).ok()?;
        Some((placed, sample))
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

    /// 某一刻的形状和姿态。摆放不是有效的数时返回 `None`。
    #[must_use]
    pub fn placed(&self, now: Time) -> Option<Placed> {
        let mut rig = Rig::new();
        let act = Act::Spin(Self::AXIS);
        let id = rig.add(None, self.seat, act, self.drive).ok()?;
        Some(Placed {
            grid: Grid::Ring(RingShape::standard()),
            pose: rig.pose(id, now)?,
        })
    }
}

/// 写成空间的附加数据。`inside` 是玩家站在这座环上时的格子坐标。
#[must_use]
pub fn encode_ring(ring: &Ring, inside: Option<&Carried>) -> Vec<u8> {
    let Seat { at, turn } = ring.seat;
    let d = ring.drive.state();
    let mut text = format!(
        "seat {} {}\ndrive {} {} {} {} {} {}\n",
        join(&at),
        join(&turn.0),
        d.start_ms,
        d.over_ms,
        d.from,
        d.rate,
        d.target,
        d.to
    );
    if let Some(c) = inside {
        let look = [c.look.yaw, c.look.pitch].map(f64::from);
        let feet = c.pos.as_dvec3().to_array();
        text += &format!("player {} {}\n", join(&feet), join(&look));
    }
    text.into_bytes()
}

fn join(v: &[f64]) -> String {
    let parts: Vec<String> = v.iter().map(f64::to_string).collect();
    parts.join(" ")
}

/// 解出摆放和玩家位置。有缺项、数目不对或不是有限值时返回 `None`。
#[must_use]
pub fn decode_ring(bytes: &[u8]) -> Option<(Ring, Option<Carried>)> {
    let text = std::str::from_utf8(bytes).ok()?;
    let line = |name: &str| {
        let mut lines = text.lines().filter_map(|l| l.split_once(' '));
        lines.find(|(k, _)| *k == name).map(|(_, v)| v)
    };
    let [x, y, z, a, b, c, d] = numbers(line("seat")?)?;
    let (start, rest) = line("drive")?.split_once(' ')?;
    let (over, rest) = rest.split_once(' ')?;
    let [from, rate, target, to] = numbers(rest)?;
    let drive = Drive::try_from(DriveState {
        start_ms: start.parse().ok()?,
        over_ms: over.parse().ok()?,
        from,
        rate,
        target,
        to,
    });
    let ring = Ring {
        seat: Seat {
            at: [x, y, z],
            turn: Quat([a, b, c, d]),
        },
        drive: drive.ok()?,
    };
    let inside = match line("player") {
        None => None,
        Some(v) => {
            let [x, y, z, yaw, pitch] = numbers(v)?.map(|v: f64| v as f32);
            let pos = Vec3::new(x, y, z);
            Some(Carried {
                pos,
                previous: pos,
                vel: Vec3::ZERO,
                look: Look { yaw, pitch },
            })
        }
    };
    Some((ring, inside))
}

fn numbers<const N: usize>(text: &str) -> Option<[f64; N]> {
    let list: Option<Vec<f64>> = text
        .split(' ')
        .map(|v| v.parse().ok().filter(|v: &f64| v.is_finite()))
        .collect();
    list?.try_into().ok()
}

#[cfg(test)]
mod tests {
    use super::*;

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
            pos: Vec3::new(3.7, 0.0, 9.1),
            previous: Vec3::new(3.7, 0.0, 9.1),
            vel: Vec3::ZERO,
            look: Look {
                yaw: 1.3,
                pitch: -0.4,
            },
        };
        let bytes = encode_ring(&ring, Some(&inside));
        let (back, who) = decode_ring(&bytes).unwrap();
        assert_eq!(back, ring);
        let who = who.unwrap();
        assert_eq!((who.pos, who.look.yaw), (inside.pos, inside.look.yaw));
        assert!(decode_ring(&encode_ring(&ring, None)).unwrap().1.is_none());
        let text = String::from_utf8(bytes).unwrap();
        assert!(decode_ring(text.replace("seat", "sea").as_bytes()).is_none());
        assert!(decode_ring(text.replace("200", "nan").as_bytes()).is_none());
        assert!(decode_ring(b"").is_none());
    }
}
