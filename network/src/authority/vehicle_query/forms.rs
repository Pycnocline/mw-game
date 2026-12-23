//! 载具消息共用的几种小格式。
use mw_motion::{Pose, Quat};
use mw_save::{Reader, Writer};

/// -1 到 1 的一档，压成一个字节。
pub(super) fn level(v: f32) -> u8 {
    (v.clamp(-1.0, 1.0) * 127.0).round() as i8 as u8
}

pub(super) fn read_level(r: &mut Reader<'_>) -> Result<f32, String> {
    Ok(f32::from(r.u8()? as i8).max(-127.0) / 127.0)
}

/// 位置和朝向用双精度，速度和转速用单精度。
pub(super) fn put_pose(w: &mut Writer, p: &Pose) {
    for x in p.at.iter().chain(&p.turn.0) {
        w.u64(x.to_bits());
    }
    for x in p.velocity.iter().chain(&p.spin) {
        w.u32((*x as f32).to_bits());
    }
}

pub(super) fn read_pose(r: &mut Reader<'_>) -> Result<Pose, String> {
    let mut v = [0.0; 13];
    for (i, v) in v.iter_mut().enumerate() {
        *v = if i < 7 {
            f64::from_bits(r.u64()?)
        } else {
            f64::from(f32::from_bits(r.u32()?))
        };
        if !v.is_finite() {
            return Err("姿态不是正常的数".into());
        }
    }
    let [x, y, z, a, b, c, d, vx, vy, vz, sx, sy, sz] = v;
    Ok(Pose {
        at: [x, y, z],
        turn: Quat([a, b, c, d]),
        velocity: [vx, vy, vz],
        spin: [sx, sy, sz],
    })
}

pub(super) fn option<T>(w: &mut Writer, v: Option<T>, put: impl FnOnce(&mut Writer, T)) {
    w.u8(u8::from(v.is_some()));
    if let Some(v) = v {
        put(w, v);
    }
}

pub(super) fn flag(r: &mut Reader<'_>) -> Result<bool, String> {
    match r.u8()? {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err("开关只能是 0 或 1".into()),
    }
}

pub(super) fn count(r: &mut Reader<'_>, most: usize) -> Result<usize, String> {
    let n = r.u32()? as usize;
    (n <= most)
        .then_some(n)
        .ok_or_else(|| "数量超出上限".into())
}

pub(super) fn end(r: &Reader<'_>) -> Result<(), String> {
    r.is_empty()
        .then_some(())
        .ok_or_else(|| "后面还有多余的字节".into())
}
