//! 大环运动状态文本解码器：严格校验版本、有限数、驱动、约束与旧档字段迁移。
use crate::habitat_constraint::{ConstraintKind, SurfaceConstraint};
use crate::ring::Ring;
use crate::ring_save::{RingDecodeError, RingSaveState, SavedRingPlayer, RING_NOTE_VERSION};
use glam::Vec3;
use mw_motion::{Drive, DriveState, Quat, Seat};
use mw_player::{Carried, Look};
use std::collections::BTreeMap;

const KNOWN_KEYS: &[&str] = &[
    "version",
    "seat",
    "drive",
    "time_ms",
    "dim",
    "player",
    "player_prev",
    "player_vel",
    "player_state",
    "player_frame",
    "player_mat",
    "constraint",
    "ext_gravity",
    "substep",
    "forge",
];

/// 解码大环存档文本，严格校验版本、有限数与必填字段，并支持旧档幂等迁移。
pub fn decode_ring_state(bytes: &[u8]) -> Result<RingSaveState, RingDecodeError> {
    let text = std::str::from_utf8(bytes).map_err(|_| RingDecodeError::InvalidUtf8)?;
    let mut fields: BTreeMap<&str, &str> = BTreeMap::new();
    let mut extensions = Vec::new();
    for raw in text.lines() {
        let line = raw.trim_end();
        if line.is_empty() {
            continue;
        }
        let Some((k, v)) = line.split_once(' ') else {
            extensions.push(line.to_owned());
            continue;
        };
        if KNOWN_KEYS.contains(&k) {
            if k != "forge" {
                fields.entry(k).or_insert(v);
            }
        } else {
            extensions.push(line.to_owned());
        }
    }
    let (version, legacy) = match fields.get("version") {
        None => (0, true),
        Some(v) => {
            let parsed: u32 = v
                .parse()
                .map_err(|_| RingDecodeError::InvalidNumber("version"))?;
            if parsed != RING_NOTE_VERSION {
                return Err(RingDecodeError::UnknownVersion(parsed));
            }
            (parsed, false)
        }
    };
    let ring = decode_ring_pose(&fields)?;
    let time_ms = match fields.get("time_ms") {
        None => None,
        Some(v) => Some(
            v.parse()
                .map_err(|_| RingDecodeError::InvalidNumber("time_ms"))?,
        ),
    };
    let dim = fields.get("dim").map(|s| (*s).to_owned());
    let mut unrecovered_fields = Vec::new();
    let player = match fields.get("player") {
        None => None,
        Some(v) => Some(decode_player(v, &fields, legacy, &mut unrecovered_fields)?),
    };
    Ok(RingSaveState {
        version: if legacy { RING_NOTE_VERSION } else { version },
        ring,
        time_ms,
        dim,
        player,
        extensions,
        migrated_from_legacy: legacy,
        unrecovered_fields,
    })
}

fn decode_ring_pose(fields: &BTreeMap<&str, &str>) -> Result<Ring, RingDecodeError> {
    let seat_raw = fields
        .get("seat")
        .ok_or(RingDecodeError::MissingField("seat"))?;
    let [x, y, z, a, b, c, d] = numbers(seat_raw, "seat")?;
    let q_norm = a * a + b * b + c * c + d * d;
    if q_norm <= 1e-12 || !q_norm.is_finite() {
        return Err(RingDecodeError::InvalidNumber("seat.turn"));
    }
    let drive_raw = fields
        .get("drive")
        .ok_or(RingDecodeError::MissingField("drive"))?;
    let (start, rest) = drive_raw
        .split_once(' ')
        .ok_or(RingDecodeError::InvalidNumber("drive"))?;
    let (over, rest) = rest
        .split_once(' ')
        .ok_or(RingDecodeError::InvalidNumber("drive"))?;
    let [from, rate, target, to] = numbers(rest, "drive")?;
    let drive = Drive::try_from(DriveState {
        start_ms: start
            .parse()
            .map_err(|_| RingDecodeError::InvalidNumber("drive.start_ms"))?,
        over_ms: over
            .parse()
            .map_err(|_| RingDecodeError::InvalidNumber("drive.over_ms"))?,
        from,
        rate,
        target,
        to,
    })
    .map_err(|e| RingDecodeError::InvalidDrive(e.to_string()))?;
    Ok(Ring {
        seat: Seat {
            at: [x, y, z],
            turn: Quat([a, b, c, d]),
        },
        drive,
    })
}

fn decode_player(
    raw_player: &str,
    fields: &BTreeMap<&str, &str>,
    legacy: bool,
    unrecovered: &mut Vec<String>,
) -> Result<SavedRingPlayer, RingDecodeError> {
    let [px, py, pz, yaw, pitch] = numbers(raw_player, "player")?;
    let pos = Vec3::new(px as f32, py as f32, pz as f32);
    let previous = match fields.get("player_prev") {
        Some(s) => {
            let [x, y, z] = numbers(s, "player_prev")?;
            Vec3::new(x as f32, y as f32, z as f32)
        }
        None => {
            if legacy {
                unrecovered.push("player.previous".into());
            }
            pos
        }
    };
    let vel = match fields.get("player_vel") {
        Some(s) => {
            let [vx, vy, vz] = numbers(s, "player_vel")?;
            Vec3::new(vx as f32, vy as f32, vz as f32)
        }
        None if legacy => {
            unrecovered.push("player.vel".into());
            Vec3::ZERO
        }
        None => return Err(RingDecodeError::MissingField("player_vel")),
    };
    let (on_ground, crouching) = match fields.get("player_state") {
        Some(s) => {
            let mut it = s.split(' ');
            let g = parse_bool(it.next(), "player_state")?;
            let cr = parse_bool(it.next(), "player_state")?;
            if it.next().is_some() {
                return Err(RingDecodeError::InvalidNumber("player_state"));
            }
            (g, cr)
        }
        None => {
            if legacy {
                unrecovered.push("player.contact".into());
            }
            (false, false)
        }
    };
    let frame = fields
        .get("player_frame")
        .map_or_else(|| "ring".to_owned(), |s| (*s).to_owned());
    let material = fields.get("player_mat").map(|s| (*s).to_owned());
    let constraint = match fields.get("constraint") {
        Some(s) => Some(decode_constraint(s)?),
        None => None,
    };
    let external_gravity = match fields.get("ext_gravity") {
        Some(s) => numbers(s, "ext_gravity")?,
        None => [0.0; 3],
    };
    let substep_accum = match fields.get("substep") {
        Some(s) => {
            let v: f32 = s
                .parse()
                .map_err(|_| RingDecodeError::InvalidNumber("substep"))?;
            if !v.is_finite() {
                return Err(RingDecodeError::NonFinite("substep"));
            }
            if v < 0.0 {
                return Err(RingDecodeError::InvalidNumber("substep"));
            }
            v
        }
        None => 0.0,
    };
    Ok(SavedRingPlayer {
        carried: Carried {
            pos,
            previous,
            vel,
            look: Look {
                yaw: yaw as f32,
                pitch: pitch as f32,
            },
        },
        on_ground,
        crouching,
        frame,
        material,
        constraint,
        external_gravity,
        substep_accum,
    })
}

fn decode_constraint(s: &str) -> Result<SurfaceConstraint, RingDecodeError> {
    let parts: Vec<&str> = s.split(' ').collect();
    if parts.len() != 5 {
        return Err(RingDecodeError::InvalidConstraint);
    }
    let kind = match parts[0] {
        "mag_boots" => ConstraintKind::MagBoots,
        "tether" => ConstraintKind::Tether,
        _ => return Err(RingDecodeError::InvalidConstraint),
    };
    let powered = parse_bool(Some(parts[1]), "constraint")?;
    let pull_accel: f64 = parts[2]
        .parse()
        .map_err(|_| RingDecodeError::InvalidConstraint)?;
    let max_accel = if parts[3] == "none" {
        None
    } else {
        let m: f64 = parts[3]
            .parse()
            .map_err(|_| RingDecodeError::InvalidConstraint)?;
        if !m.is_finite() || m < 0.0 {
            return Err(RingDecodeError::InvalidConstraint);
        }
        Some(m)
    };
    let reach: f64 = parts[4]
        .parse()
        .map_err(|_| RingDecodeError::InvalidConstraint)?;
    if !pull_accel.is_finite() || pull_accel < 0.0 || !reach.is_finite() || reach < 0.0 {
        return Err(RingDecodeError::InvalidConstraint);
    }
    Ok(SurfaceConstraint {
        kind,
        powered,
        pull_accel,
        max_accel,
        reach,
    })
}

fn parse_bool(raw: Option<&str>, field: &'static str) -> Result<bool, RingDecodeError> {
    match raw {
        Some("0") => Ok(false),
        Some("1") => Ok(true),
        _ => Err(RingDecodeError::InvalidNumber(field)),
    }
}

fn numbers<const N: usize>(text: &str, field: &'static str) -> Result<[f64; N], RingDecodeError> {
    let mut out = Vec::with_capacity(N);
    for token in text.split(' ') {
        let val: f64 = token
            .parse()
            .map_err(|_| RingDecodeError::InvalidNumber(field))?;
        if !val.is_finite() {
            return Err(RingDecodeError::NonFinite(field));
        }
        out.push(val);
    }
    out.try_into()
        .map_err(|_| RingDecodeError::InvalidNumber(field))
}
