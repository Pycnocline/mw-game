//! 出生点搜索（terrain-generation.md 第 3 节）：固定顺序的候选点，三条检查，
//! 并行检查时仍选序号最小的通过者。

use crate::dispatch::{SerialDispatch, WorkDispatch};
use crate::generator::WorldGen;
use crate::terrain::SEA_LEVEL;
use mw_world::{BlockPos, Chunk, ChunkPos, Coord};
use std::collections::HashMap;

#[derive(Clone, Debug)]
pub struct SpawnPreset {
    pub spacing: i64,
    pub rings: i64,
    pub patch: i64,
    pub patch_radius: i64,
    pub flat_tolerance: i64,
    pub water_radius: i64,
    pub outcrop_radius: i64,
    pub threads: usize,
}

impl Default for SpawnPreset {
    fn default() -> Self {
        SpawnPreset {
            spacing: 64,
            rings: 4,
            patch: 32,
            patch_radius: 128,
            flat_tolerance: 2,
            water_radius: 64,
            outcrop_radius: 96,
            threads: 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Reject {
    NoFlatPatch,
    NoStandableCell,
    NoWater,
    NoOutcrop,
    NoSpecialty,
    NoNearOre,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spawn {
    pub index: usize,
    pub candidate: (i64, i64),
    pub x: i64,
    pub y: i64,
    pub z: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpawnFailure {
    pub candidates: usize,
    pub reasons: Vec<(usize, Reject)>,
}

/// 原点，再按圈：第 r 圈从 (−r, −r) 起依次沿 +x、+z、−x、−z，各角只计一次。
pub fn candidates(p: &SpawnPreset) -> Vec<(i64, i64)> {
    let mut v = vec![(0, 0)];
    for r in 1..=p.rings {
        let ring = (-r..r)
            .map(|i| (i, -r))
            .chain((-r..r).map(|j| (r, j)))
            .chain((-r + 1..=r).rev().map(|i| (i, r)))
            .chain((-r + 1..=r).rev().map(|j| (-r, j)));
        v.extend(ring.map(|(i, j)| (i * p.spacing, j * p.spacing)));
    }
    v
}

/// 出生点周围没有树干、树叶的半径（格）。
const CLEARING: i64 = 4;

struct Cache<'a> {
    wg: &'a WorldGen,
    chunks: HashMap<ChunkPos, Chunk>,
}

impl Cache<'_> {
    fn block(&mut self, x: i64, y: i64, z: i64) -> mw_world::BlockId {
        let b = BlockPos::new(x as Coord, y as Coord, z as Coord);
        let wg = self.wg;
        self.chunks
            .entry(b.chunk())
            .or_insert_with(|| wg.chunk(b.chunk()))
            .get(b.local())
    }

    fn standable(&mut self, x: i64, y: i64, z: i64) -> bool {
        let p = &self.wg.palette;
        let feet = self.block(x, y, z);
        let ground = [p.air, p.water, p.leaves, p.log].contains(&feet);
        let air = p.air;
        let flora = |b: mw_world::BlockId| p.decor.is_flora(b);
        // 脚下是实地，头顶留出余量；周围一圈只许矮草，几步之内没有树，落地就有空地。
        !ground
            && (1..=4).all(|d| self.block(x, y + d, z) == air)
            && (-1..=1).all(|dz| {
                (-1..=1).all(|dx| {
                    (1..=3).all(|d| {
                        let b = self.block(x + dx, y + d, z + dz);
                        b == air || (d == 1 && flora(b))
                    })
                })
            })
            && self.clear_of_trees(x, y, z)
    }

    fn clear_of_trees(&mut self, x: i64, y: i64, z: i64) -> bool {
        let p = &self.wg.palette;
        (-CLEARING..=CLEARING).all(|dz| {
            (-CLEARING..=CLEARING)
                .all(|dx| (1..=8).all(|d| !p.is_tree(self.block(x + dx, y + d, z + dz))))
        })
    }
}

fn flat_patches(wg: &WorldGen, c: (i64, i64), p: &SpawnPreset) -> Vec<(i64, i64)> {
    let (n, s) = (p.patch_radius * 2 / 4, p.patch / 4);
    let (x0, z0) = (c.0 - p.patch_radius, c.1 - p.patch_radius);
    let mut agg = vec![(i64::MAX, i64::MIN); (n * n) as usize];
    for bz in 0..n {
        for bx in 0..n {
            let a = &mut agg[(bz * n + bx) as usize];
            for (dz, dx) in (0..4).flat_map(|z| (0..4).map(move |x| (z, x))) {
                let h = wg
                    .height
                    .surface(wg.seed, x0 + bx * 4 + dx, z0 + bz * 4 + dz);
                *a = (a.0.min(h), a.1.max(h));
            }
        }
    }
    let inside = |x: i64, z: i64| (x - c.0).pow(2) + (z - c.1).pow(2) <= p.patch_radius.pow(2);
    let mut found = Vec::new();
    for u in 0..=n - s {
        for v in 0..=n - s {
            let (bx, bz) = (x0 + u * 4, z0 + v * 4);
            let corners = [(0, 0), (p.patch, 0), (0, p.patch), (p.patch, p.patch)];
            if !corners.iter().all(|(dx, dz)| inside(bx + dx, bz + dz)) {
                continue;
            }
            let (lo, hi) = (v..v + s)
                .flat_map(|j| (u..u + s).map(move |i| (i, j)))
                .map(|(i, j)| agg[(j * n + i) as usize])
                .fold((i64::MAX, i64::MIN), |a, b| (a.0.min(b.0), a.1.max(b.1)));
            if lo > SEA_LEVEL && hi - lo <= p.flat_tolerance {
                found.push((bx, bz));
            }
        }
    }
    let mid = |b: &(i64, i64)| (b.0 + p.patch / 2 - c.0).pow(2) + (b.1 + p.patch / 2 - c.1).pow(2);
    found.sort_by_key(|b| (mid(b), b.1, b.0));
    found
}

pub fn check_candidate(
    wg: &WorldGen,
    index: usize,
    c: (i64, i64),
    p: &SpawnPreset,
) -> Result<Spawn, Reject> {
    let patches = flat_patches(wg, c, p);
    if patches.is_empty() {
        return Err(Reject::NoFlatPatch);
    }
    let mut cache = Cache {
        wg,
        chunks: HashMap::new(),
    };
    let mut spot = None;
    'outer: for (bx, bz) in patches.iter().take(8) {
        let mid = (bx + p.patch / 2, bz + p.patch / 2);
        let mut cells: Vec<(i64, i64)> = (0..p.patch)
            .flat_map(|z| (0..p.patch).map(move |x| (bx + x, bz + z)))
            .collect();
        cells.sort_by_key(|(x, z)| ((x - mid.0).pow(2) + (z - mid.1).pow(2), *z, *x));
        for (x, z) in cells {
            let y = wg.height.surface(wg.seed, x, z);
            if cache.standable(x, y, z) {
                spot = Some((x, y + 1, z));
                break 'outer;
            }
        }
    }
    let (x, y, z) = spot.ok_or(Reject::NoStandableCell)?;
    let near = |r: i64, px: i64, pz: i64| (px - x).pow(2) + (pz - z).pow(2) <= r * r;
    let r = p.water_radius;
    let water = (z - r..=z + r).any(|pz| {
        (x - r..=x + r).any(|px| near(r, px, pz) && wg.height.surface(wg.seed, px, pz) < SEA_LEVEL)
    });
    if !water {
        return Err(Reject::NoWater);
    }
    let r = p.outcrop_radius;
    let outcrop = wg
        .deposits
        .anchors_in(
            wg.seed,
            &*wg.height,
            x - r - 4,
            z - r - 4,
            x + r + 4,
            z + r + 4,
        )
        .iter()
        .any(|d| {
            d.columns(wg.seed, &*wg.height, wg.deposits.kinds())
                .iter()
                .any(|(ox, oz)| near(r, *ox, *oz))
        });
    if !outcrop {
        return Err(Reject::NoOutcrop);
    }
    Ok(Spawn {
        index,
        candidate: c,
        x,
        y,
        z,
    })
}

pub fn find_spawn(wg: &WorldGen, preset: &SpawnPreset) -> Result<Spawn, SpawnFailure> {
    find_spawn_with(wg, preset, Ok)
}

/// 候选通过三项检查后，再交给 `extra` 追加检查（如保底）。
/// 串行检查，兼容入口；并行请用 [`find_spawn_with_dispatch`]。
pub fn find_spawn_with<T: Send>(
    wg: &WorldGen,
    preset: &SpawnPreset,
    extra: impl Fn(Spawn) -> Result<T, Reject> + Sync,
) -> Result<T, SpawnFailure> {
    find_spawn_with_dispatch(wg, preset, 1, &SerialDispatch, extra)
}

/// 按批通过宿主派发器检查候选，返回序号最小的通过者。
pub fn find_spawn_with_dispatch<T: Send>(
    wg: &WorldGen,
    preset: &SpawnPreset,
    batch_size: usize,
    dispatch: &impl WorkDispatch,
    extra: impl Fn(Spawn) -> Result<T, Reject> + Sync,
) -> Result<T, SpawnFailure> {
    // 落在宜居生态里的候选先查，其余按原顺序兜底；序号仍是原候选序号。
    let mut list: Vec<(usize, (i64, i64))> = candidates(preset).into_iter().enumerate().collect();
    list.sort_by_key(|(_, c)| !wg.climate.biome(wg.seed, c.0, c.1).habitable());
    let step = batch_size.max(1);
    let mut reasons = Vec::new();
    for batch in list.chunks(step) {
        struct Slot<U> {
            idx: usize,
            c: (i64, i64),
            out: Option<Result<U, Reject>>,
        }
        let mut slots: Vec<Slot<T>> = batch
            .iter()
            .map(|&(idx, c)| Slot { idx, c, out: None })
            .collect();
        dispatch.for_each(&mut slots, |slot| {
            slot.out = Some(check_candidate(wg, slot.idx, slot.c, preset).and_then(&extra));
        });
        for slot in slots {
            match slot.out.expect("每个候选都已检查") {
                Ok(s) => return Ok(s),
                Err(e) => reasons.push((slot.idx, e)),
            }
        }
    }
    Err(SpawnFailure {
        candidates: list.len(),
        reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn candidate_order_matches_design() {
        let c = candidates(&SpawnPreset::default());
        assert_eq!(c.len(), 81);
        assert_eq!(c[..2], [(0, 0), (-64, -64)]);
        assert_eq!(c[2], (0, -64));
        assert_eq!(c[3], (64, -64));
        assert_eq!(c[4], (64, 0));
        assert_eq!(c[8], (-64, 0));
        let mut s = c.clone();
        s.sort();
        s.dedup();
        assert_eq!(s.len(), 81);
        assert_eq!(c[80], (-256, -192));
    }
}
