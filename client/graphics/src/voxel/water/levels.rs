//! 水面在哪些高度：上传区块时记下各个高度的水面，画的时候选出画面里最大的
//! 一两个高度。一张平面倒影只能照着一个高度画。
use super::seas::{liveliness, Open, Tones, STILL};
use crate::effect::FarSea;
use crate::voxel::quads::quads;
use glam::{Vec2, Vec3};
use mw_scene::voxel::vertex::flags;
use mw_scene::voxel::{ChunkVertex, MeshPart};
use std::collections::{HashMap, HashSet};

/// 高度按这么多分之一格归并。
const STEPS: f32 = 64.;
/// 换到别的高度要多出这么多倍才算数，免得两片水差不多时来回跳。
const KEEP: f32 = 1.5;
/// 视点比水面高不到 `BESIDE`、离区块里那片水的中心不到 `NEAR`，算站在水边。
const BESIDE: f32 = 6.;
const NEAR: f32 = 16.;
/// 相差不到这么多的不另画一张：流水一级级低下去，每级都很小。
const APART: f32 = 0.6;
/// 第二个高度至少要占到第一个的这么多，才值得多画一遍。
const SECOND: f32 = 0.03;

/// 水面实际画在多高，相对网格里记的高度。与 `shaders/top/water.wgsl` 的 `water_vs` 一致。
fn drawn(v: &ChunkVertex) -> f32 {
    let coarse = v.flags & flags::FINE_UV == 0;
    v.pos[1] - 0.1 - if coarse { 0.125 } else { 0. }
}

/// 一个区块里同一高度的水面。
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Sheet {
    height: f32,
    pub(super) area: f32,
    /// 各块水面中心按面积加权的和，减过渲染原点的横竖两项。
    pub(super) spread: Vec2,
    /// 天光按面积加权的和，全亮为 1。
    sky: f32,
    /// 各种水色分别占多少，按编号。盖在地下的水只算一点点。
    tones: Tones,
}

/// 各区块里的水面，一个高度一项。
#[derive(Default)]
pub(in crate::voxel) struct Levels {
    pub(super) sheets: HashMap<[i32; 3], Vec<Sheet>>,
    /// 每个高度在已加载范围里一共有多大。
    totals: HashMap<i32, f32>,
    /// 各处露天的水面，算水有多清。
    pub(super) open: Open,
    /// 已加载的区块，没有水的也在内。
    pub(super) known: HashSet<[i32; 3]>,
}

/// 一个区块里露天的水面，和各种水色。
fn whole(sheets: &[Sheet]) -> (f32, Tones) {
    let tones = |k: usize| sheets.iter().map(|s| s.tones[k]).sum();
    let open = sheets.iter().map(|s| s.sky).sum();
    (open, std::array::from_fn(tones))
}

fn id(height: f32) -> i32 {
    (height * STEPS).round() as i32
}

impl Levels {
    /// 记下区块 `key` 的水面；没有水就忘掉它。
    pub fn learn(&mut self, key: [i32; 3], part: &MeshPart) {
        let mut found: Vec<Sheet> = Vec::new();
        let valid = part.is_valid();
        for quad in quads(part).filter(|_| valid) {
            let v = quad.map(|i| &part.vertices[i as usize]);
            let all = v.iter().fold(u8::MAX, |all, v| all & v.flags);
            if all & flags::LIQUID == 0 || all & flags::EMISSIVE != 0 {
                continue;
            }
            let [a, b, c, d] = v.map(|v| Vec3::from(v.pos));
            let area = (c - a).cross(d - b).length() * 0.5;
            let height = (key[1] * 16) as f32 + drawn(v[0]);
            let sky = v.iter().map(|v| f32::from(v.sky_light)).sum::<f32>() / 1020. * area;
            let middle = Vec2::new((a.x + c.x) * 0.5, (a.z + c.z) * 0.5);
            let corner = Vec2::new(key[0] as f32, key[2] as f32) * 16.;
            let spread = (corner + middle) * area;
            let mut tones = Tones::default();
            for v in v {
                tones[usize::from(v.flags >> 4 & 3)] += (sky + 0.02 * area) / 4.;
            }
            match found.iter_mut().find(|s| s.height == height) {
                Some(s) => {
                    s.area += area;
                    s.spread += spread;
                    s.sky += sky;
                    (0..4).for_each(|k| s.tones[k] += tones[k]);
                }
                None => found.push(Sheet {
                    height,
                    area,
                    spread,
                    sky,
                    tones,
                }),
            }
        }
        found.retain(|s| s.area > 0.);
        self.forget(&key);
        self.known.insert(key);
        self.open.add(key, whole(&found));
        if !found.is_empty() {
            for s in &found {
                *self.totals.entry(id(s.height)).or_default() += s.area;
            }
            self.sheets.insert(key, found);
        }
    }

    pub fn forget(&mut self, key: &[i32; 3]) {
        let sheets = self.sheets.remove(key).unwrap_or_default();
        if self.known.remove(key) {
            self.open.remove(*key, whole(&sheets));
        }
        for s in sheets {
            if let Some(sum) = self.totals.get_mut(&id(s.height)) {
                *sum -= s.area;
                if *sum < 0.5 {
                    self.totals.remove(&id(s.height));
                }
            }
        }
    }

    /// `at` 所在的区块里，高度离 `at` 不到半格的水面画在多高。
    pub fn over(&self, at: Vec3) -> Option<f32> {
        let key = |y: f32| [at.x, y, at.z].map(|v| (v / 16.).floor() as i32);
        // 水面正好在区块分界上时，它记在下面那个区块里。
        let near = [key(at.y), key(at.y - 1.)];
        let sheets = near.iter().filter_map(|k| self.sheets.get(k)).flatten();
        let off = |s: &&Sheet| (s.height - at.y).abs();
        let best = sheets.min_by(|a, b| off(a).total_cmp(&off(b)))?;
        (off(&best) < 0.5).then_some(best.height)
    }

    /// 看得见的水里总面积最大的几个高度，和各自的波纹大小。空位的高度填非常低的值。
    /// `far` 是加载范围之外的海，和同一高度的近处水算一片，看不看得见近处都一样。
    pub fn lively<const N: usize>(
        &self,
        seen: impl Iterator<Item = [i32; 3]>,
        far: Option<FarSea>,
    ) -> [(f32, f32); N] {
        let total = |h: f32| self.totals.get(&id(h)).copied().unwrap_or_default();
        let whole = |sea: FarSea| (sea.height, sea.area + total(sea.height));
        let mut out: Vec<(f32, f32)> = far.map(whole).into_iter().collect();
        for s in seen.filter_map(|key| self.sheets.get(&key)).flatten() {
            if !out.iter().any(|(h, _)| id(*h) == id(s.height)) {
                out.push((s.height, total(s.height)));
            }
        }
        out.sort_by(|a, b| b.1.total_cmp(&a.1));
        std::array::from_fn(|i| {
            out.get(i)
                .map_or((super::planar::ABSENT, STILL), |&(h, area)| {
                    (h, liveliness(area))
                })
        })
    }

    /// 选出画面里占得最大的一两个水面高度，都低于视点。`last` 是上一帧的结果；同一个高度
    /// 留在原来的位置上，沿用它的画面才省事。
    pub fn choose(
        &self,
        seen: impl Iterator<Item = [i32; 3]>,
        eye: Vec3,
        last: [Option<f32>; 2],
    ) -> [Option<f32>; 2] {
        let was = |h: f32| last.iter().position(|l| l.is_some_and(|l| id(l) == id(h)));
        let mut votes: Vec<(f32, f32)> = Vec::new();
        // 眼前的水：离得最近的高度和距离。
        let mut close = (f32::MAX, None);
        let sheets = seen.filter_map(|key| self.sheets.get(&key)).flatten();
        for s in sheets.filter(|s| s.height < eye.y) {
            let at = s.spread / s.area;
            let to = Vec3::new(at.x, s.height, at.y) - eye;
            // 在画面里占多大：越远越小，越斜越扁。
            // 见不到天的多半是被地面盖住的地下水，让着露天的。
            let open = 0.02 + s.sky / s.area;
            if eye.y - s.height < BESIDE && to.length() < close.0.min(NEAR) {
                close = (to.length(), Some(s.height));
            }
            let vote = open * s.area * -to.y / (to.length_squared() + 16.).powf(1.5);
            match votes.iter_mut().find(|(h, _)| id(*h) == id(s.height)) {
                Some((_, sum)) => *sum += vote,
                None => votes.push((s.height, vote)),
            }
        }
        for (h, sum) in &mut votes {
            if was(*h).is_some() {
                *sum *= KEEP;
            }
        }
        votes.sort_by(|a, b| b.1.total_cmp(&a.1));
        let Some(&(first, most)) = votes.first() else {
            return [None; 2];
        };
        // 流动的水一格低一点，和它挨着的高度算作同一片。
        let second = votes[1..]
            .iter()
            .find(|(h, _)| (h - first).abs() > APART)
            .filter(|(_, sum)| *sum > most * SECOND)
            .map(|(h, _)| *h);
        // 看不出远处的大片水有没有被墙挡住，所以眼前的水总有一个位置。
        let second = close.1.filter(|h| (h - first).abs() > APART).or(second);
        let mut out = [Some(first), second];
        if was(first) == Some(1) || second.is_some_and(|h| was(h) == Some(0)) {
            out.swap(0, 1);
        }
        out
    }
}

#[cfg(test)]
mod tests;
