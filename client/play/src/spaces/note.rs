//! 大环的附加数据：摆放、转动，以及玩家存档时站在它的哪里。写成一行一项的文本。
use super::Ring;
use glam::Vec3;
use mw_motion::{Drive, DriveState, Quat, Seat};
use mw_player::{Carried, Look};

pub(super) fn encode(ring: &Ring, inside: Option<&Carried>) -> Vec<u8> {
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
pub(super) fn decode(bytes: &[u8]) -> Option<(Ring, Option<Carried>)> {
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
        let bytes = encode(&ring, Some(&inside));
        let (back, who) = decode(&bytes).unwrap();
        assert_eq!(back, ring);
        let who = who.unwrap();
        assert_eq!((who.pos, who.look.yaw), (inside.pos, inside.look.yaw));
        assert!(decode(&encode(&ring, None)).unwrap().1.is_none());
        let text = String::from_utf8(bytes).unwrap();
        assert!(decode(text.replace("seat", "sea").as_bytes()).is_none());
        assert!(decode(text.replace("200", "nan").as_bytes()).is_none());
        assert!(decode(b"").is_none());
    }
}
