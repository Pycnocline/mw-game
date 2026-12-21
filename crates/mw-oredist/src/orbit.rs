//! 轨道位：轨道站与气态抽吸用的虚拟坐标。不放方块、不读区块，只由区域、种子与矩形决定。

use mw_worldgen::hash::{below, hash3};

/// 轨道位单元边长（格）。待平衡。
pub const ORBIT_CELL: i64 = 512;
/// 轨道位到单元边的最小距离；相邻轨道位因此至少相距 193 格。待平衡。
pub const ORBIT_MARGIN: i64 = 96;
/// 轨道位的固定高度。待平衡。
pub const ORBIT_Y: i64 = 128;
/// 单元判定（万分之一）低于此值为气态位。待平衡。
pub const GAS_BELOW: u64 = 2500;
/// 判定不低于 [`GAS_BELOW`] 且低于此值为岩质位，其余没有轨道位。待平衡。
pub const ROCK_BELOW: u64 = 6000;
/// 一次查询最多枚举的单元数，超过返回空。
pub const MAX_ORBIT_CELLS: i64 = 1 << 16;

const SALT: u32 = 0x4f42_0000;

/// 轨道位种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrbitKind {
    /// 气态天体轨道位，抽吸器只能在此开工。
    Gas,
    /// 岩质轨道位。
    Rock,
}

/// 一个轨道位。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrbitSlot {
    /// 区域名称：`deep` 或 `reef`。
    pub region: &'static str,
    /// 种类。
    pub kind: OrbitKind,
    /// 位置 `[x, y, z]`。
    pub pos: [i64; 3],
}

// 只有深外域与浮礁带能建站体；序号沿用区域表的顺序，决定盐值。
fn site(region: &str) -> Option<(&'static str, u32)> {
    match region {
        "deep" => Some(("deep", 3)),
        "reef" => Some(("reef", 4)),
        _ => None,
    }
}

/// 该区域能否建轨道站体。
pub fn station_allowed(region: &str) -> bool {
    site(region).is_some()
}

/// 水平位置落在闭矩形 `rect = [x0, z0, x1, z1]` 内的轨道位，先 z 单元后 x 单元排列。
/// 不能建站体的区域、反向或过大的矩形返回空。
pub fn orbit_slots_in(region: &str, seed: i64, rect: [i64; 4]) -> Vec<OrbitSlot> {
    let Some((region, index)) = site(region) else {
        return vec![];
    };
    let [x0, z0, x1, z1] = rect;
    if x0 > x1 || z0 > z1 {
        return vec![];
    }
    let cell = |v: i64| v.div_euclid(ORBIT_CELL);
    let (cx0, cx1, cz0, cz1) = (cell(x0), cell(x1), cell(z0), cell(z1));
    if (cx1 - cx0 + 1).saturating_mul(cz1 - cz0 + 1) > MAX_ORBIT_CELLS {
        return vec![];
    }
    let span = (ORBIT_CELL - 2 * ORBIT_MARGIN) as u64;
    let mut out = vec![];
    for cz in cz0..=cz1 {
        for cx in cx0..=cx1 {
            // 每个区域占 256 个盐：0 判定种类，1、2 取位置。
            let roll =
                |slot: u32, n: u64| below(hash3(seed, SALT + index * 256 + slot, cx, 0, cz), n);
            let kind = match roll(0, 10_000) {
                r if r < GAS_BELOW => OrbitKind::Gas,
                r if r < ROCK_BELOW => OrbitKind::Rock,
                _ => continue,
            };
            let place = |c: i64, slot| {
                c.checked_mul(ORBIT_CELL)?
                    .checked_add(ORBIT_MARGIN + roll(slot, span) as i64)
            };
            let (Some(x), Some(z)) = (place(cx, 1), place(cz, 2)) else {
                continue;
            };
            if (x0..=x1).contains(&x) && (z0..=z1).contains(&z) {
                out.push(OrbitSlot {
                    region,
                    kind,
                    pos: [x, ORBIT_Y, z],
                });
            }
        }
    }
    out
}
