//! 耦合入口的纯整数几何判定与足迹工具，供 [`crate::portal_carve`] 内部调用。

use crate::hash::{below, hash2_versioned};
use crate::portals::{PortalKind, PortalSpec};
use crate::terrain::SEA_LEVEL;

pub(crate) const PORTAL_VERSION: u32 = 2;
/// 喉道底高抖动散列盐值（与 `portal_carve::SALT_PORTAL_FLOOR_DROP` 一致）。
pub(crate) const SALT_FLOOR_DROP: u32 = 0xF21;
pub(crate) const CLIFF_CAP: i64 = 6;
pub(crate) const RIM_PAD: i64 = 3;
pub(crate) const MIN_Y: i64 = 2;
/// 跨区块查询外扩上限：覆盖最长 `ThermalFissure`（半长 18）、`CliffMouth`（12+r）与口缘环。
pub(crate) const QUERY_PAD: i64 = 22;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Act {
    None,
    Air,
    Water,
    Seal,
    Vent,
}

fn h2(seed: i64, x: i64, z: i64) -> u64 {
    hash2_versioned(PORTAL_VERSION, seed, SALT_FLOOR_DROP, x, z)
}

pub(crate) fn fissure_half(seed: i64, p: &PortalSpec) -> i64 {
    let h = h2(seed, p.anchor.0 ^ 0x5A5A, p.anchor.2 ^ 0xA5A5);
    (16 + below(h, 21) as i64) / 2
}

pub(crate) fn fissure_hit(seed: i64, p: &PortalSpec, al: i64, ac: i64, pad: i64) -> bool {
    let hw = (i64::from(p.radius).clamp(3, 6) / 2).max(1);
    let bend = al.div_euclid(4).rem_euclid(2) * 2 - 1;
    al.abs() <= fissure_half(seed, p) + pad && (ac - bend).abs() <= hw + pad
}

pub(crate) fn axes(p: &PortalSpec, x: i64, z: i64) -> (i64, i64, i64, i64) {
    let (dx, dz) = (x - p.anchor.0, z - p.anchor.2);
    let (ux, uz) = (i64::from(p.dir_q8.0), i64::from(p.dir_q8.1));
    (
        dx,
        dz,
        (dx * ux + dz * uz) / 256,
        (dx * -uz + dz * ux) / 256,
    )
}

/// 入口真实水平足迹半径（含口缘硬化带）。
pub(crate) fn reach(seed: i64, p: &PortalSpec) -> i64 {
    let r = i64::from(p.radius);
    let extra = match p.kind {
        PortalKind::ThermalFissure => fissure_half(seed, p).max(r),
        PortalKind::CliffMouth => 12 + r,
        PortalKind::SeaCave => r + 4,
        _ => r,
    };
    extra + RIM_PAD
}

pub(crate) fn hits_box(seed: i64, p: &PortalSpec, x0: i64, z0: i64, x1: i64, z1: i64) -> bool {
    let rr = reach(seed, p);
    p.anchor.0 + rr >= x0 && p.anchor.0 - rr <= x1 && p.anchor.2 + rr >= z0 && p.anchor.2 - rr <= z1
}

/// 判断列 `(x, z)` 是否位于入口的解封足迹内（含 `ThermalFissure` 两端折线缝）。
pub(crate) fn unlocks_column(seed: i64, p: &PortalSpec, x: i64, z: i64) -> bool {
    let (dx, dz, al, ac) = axes(p, x, z);
    let r = i64::from(p.radius);
    if p.kind == PortalKind::ThermalFissure {
        fissure_hit(seed, p, al, ac, 0)
    } else {
        dx * dx + dz * dz <= r * r
    }
}

pub(crate) fn in_rim(seed: i64, p: &PortalSpec, x: i64, z: i64) -> bool {
    let (dx, dz, al, ac) = axes(p, x, z);
    let r = i64::from(p.radius);
    match p.kind {
        PortalKind::ThermalFissure => fissure_hit(seed, p, al, ac, RIM_PAD),
        PortalKind::CliffMouth => {
            (-RIM_PAD..=12 + r + RIM_PAD).contains(&al) && ac.abs() <= r + RIM_PAD
        }
        PortalKind::SeaCave => dx * dx + dz * dz <= (r + 4 + RIM_PAD).pow(2),
        _ => dx * dx + dz * dz <= (r + RIM_PAD).pow(2),
    }
}

fn in_stream(p: &PortalSpec, dx: i64, dz: i64, y: i64, top: i64, d: i64) -> bool {
    let sh = (top - y).clamp(0, d);
    let (sx, sz) = (
        dx - sh * i64::from(p.dir_q8.0) / 256,
        dz - sh * i64::from(p.dir_q8.1) / 256,
    );
    sx * sx + sz * sz <= i64::from(p.radius).pow(2)
}

pub(crate) fn classify(
    seed: i64,
    p: &PortalSpec,
    x: i64,
    y: i64,
    z: i64,
    surf: i64,
    n: i64,
) -> Act {
    let (dx, dz, al, ac) = axes(p, x, z);
    let r = i64::from(p.radius);
    let (top, bot) = (p.throat_top.min(surf), p.throat_bottom.max(MIN_Y));
    let d = (top - bot).max(1);
    let fy = bot + below(h2(seed, x ^ p.anchor.0, z ^ p.anchor.2), 3) as i64;
    let wet = |w: bool| if w { Act::Water } else { Act::Air };
    match p.kind {
        PortalKind::Sinkhole => {
            let rb = (r * 2 / 3).max(1);
            let eff = (rb + (r - rb) * (y - bot).clamp(0, d) / d + n).clamp(1, r);
            ((bot..=surf).contains(&y) && dx * dx + dz * dz <= eff * eff).then_some(Act::Air)
        }
        PortalKind::SinkingStream if y == fy - 1 && in_stream(p, dx, dz, fy, top, d) => {
            Some(Act::Seal)
        }
        PortalKind::SinkingStream
            if (fy..=surf).contains(&y) && in_stream(p, dx, dz, y, top, d) =>
        {
            Some(wet(y == fy && p.has_water))
        }
        PortalKind::ResurgenceSpring if ac.abs() <= r && (-r..=r).contains(&al) => {
            let lo = (SEA_LEVEL - 4).max(MIN_Y);
            let hi = (lo + r + 2).min(top.max(SEA_LEVEL + 2));
            (y == lo - 1).then_some(Act::Seal).or_else(|| {
                (lo..=hi)
                    .contains(&y)
                    .then(|| wet(p.has_water && y <= SEA_LEVEL.min(top - 1)))
            })
        }
        PortalKind::CliffMouth if (-r..=12 + r).contains(&al) => {
            let cap = if al > r { surf - CLIFF_CAP } else { surf };
            let dy = y - (bot + r).min(surf - CLIFF_CAP).max(bot);
            ((bot..=cap).contains(&y) && ac * ac + dy * dy <= (r + n).clamp(1, r).pow(2))
                .then_some(Act::Air)
        }
        PortalKind::SeaCave if ac.abs() <= r && al.abs() <= r + 4 => {
            let sb = p.throat_bottom.clamp(MIN_Y, SEA_LEVEL - 2);
            (sb..=(SEA_LEVEL + r + 2).max(sb + 4))
                .contains(&y)
                .then(|| wet(y <= SEA_LEVEL))
        }
        PortalKind::ThermalFissure if fissure_hit(seed, p, al, ac, 0) => {
            (x == p.anchor.0 && z == p.anchor.2 && y == fy)
                .then_some(Act::Vent)
                .or_else(|| (fy..=surf).contains(&y).then_some(Act::Air))
        }
        _ => None,
    }
    .unwrap_or(Act::None)
}
