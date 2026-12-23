//! 保底（biome-catalog.md 第 3 节）：出生点半径内每种必需特产至少有一处来源。
//! 缺项从气候格点中选温湿度档与目标相邻的位置，按稳定编号分配，冲突时改派。

use crate::climate::tiers_of;
use crate::dispatch::{SerialDispatch, WorkDispatch};
use crate::generator::WorldGen;
use crate::spawn::{find_spawn_with_dispatch, Reject, Spawn, SpawnFailure, SpawnPreset};
use crate::specialty::{natural_sources, GuaranteeStage, Override, SPECIALTIES};
use crate::starter::StarterOre;
use crate::terrain::SEA_LEVEL;

#[derive(Clone, Debug)]
pub struct GuaranteePreset {
    /// 必需特产的编号，按稳定顺序处理。
    pub required: Vec<usize>,
    pub radius: i64,
    /// 补充点与出生点的最小距离，避开出生点的三项检查范围。
    pub keep_clear: i64,
    /// 出生点附近一定要露头的矿。默认没有要求。
    pub near_ores: Vec<NearOre>,
    /// 出生点旁边另补的浅矿，数量够做出第一条产线。默认不补。
    pub starter_ores: Vec<StarterOre>,
}

/// 一种矿的主矿床须在出生点 `radius` 格内至少有一处露头。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NearOre {
    /// 矿石的方块名，如 `base:ore_tin`。
    pub block: String,
    /// 水平距离上限，格。
    pub radius: i64,
}

impl NearOre {
    fn met(&self, wg: &WorldGen, at: (i64, i64)) -> bool {
        // 露头可偏离矿床中心几格，查找范围放宽一点再按露头位置核对。
        let r = self.radius + 4;
        let kinds = wg.deposits.kinds();
        let Some(ore) = wg.palette.ore_named(&self.block) else {
            return false;
        };
        wg.deposits
            .anchors_in(wg.seed, &*wg.height, at.0 - r, at.1 - r, at.0 + r, at.1 + r)
            .iter()
            .filter(|d| kinds[d.kind].main.0 == ore)
            .any(|d| {
                d.columns(wg.seed, &*wg.height, kinds)
                    .iter()
                    .any(|c| d2(*c, at) <= self.radius * self.radius)
            })
    }
}

impl Default for GuaranteePreset {
    fn default() -> Self {
        GuaranteePreset {
            required: (0..SPECIALTIES.len()).collect(),
            radius: 1024,
            keep_clear: 136,
            near_ores: Vec::new(),
            starter_ores: Vec::new(),
        }
    }
}

pub(crate) fn d2(a: (i64, i64), b: (i64, i64)) -> i64 {
    (a.0 - b.0).pow(2) + (a.1 - b.1).pow(2)
}

/// 缺项 `s` 的候选格点，按距离平方、x、z 升序。
fn node_candidates(
    wg: &WorldGen,
    s: usize,
    at: (i64, i64),
    p: &GuaranteePreset,
) -> Vec<(i64, i64)> {
    let step = wg.climate.node_spacing();
    let targets = tiers_of(SPECIALTIES[s]);
    let reach = p.radius / step + 1;
    let (cx, cz) = (at.0.div_euclid(step), at.1.div_euclid(step));
    let mut v = Vec::new();
    for gz in cz - reach..=cz + reach {
        for gx in cx - reach..=cx + reach {
            let n = (gx * step, gz * step);
            let (t, h) = wg.climate.tiers(wg.seed, n.0, n.1);
            let near = targets
                .iter()
                .any(|(tt, th)| tt.abs_diff(t) <= 1 && th.abs_diff(h) <= 1);
            let d = d2(n, at);
            if near
                && d <= p.radius * p.radius
                && d > p.keep_clear.pow(2)
                && wg.height.surface(wg.seed, n.0, n.1) > SEA_LEVEL
            {
                v.push(n);
            }
        }
    }
    v.sort_by_key(|n| (d2(*n, at), n.0, n.1));
    v
}

/// 为 `at` 处的出生点规划保底。成功返回补充点，失败返回无法满足的特产编号。
pub fn plan(
    wg: &WorldGen,
    at: (i64, i64),
    p: &GuaranteePreset,
) -> Result<Vec<Override>, Vec<usize>> {
    let ctx = wg.ctx();
    let r = p.radius;
    let missing: Vec<usize> = p
        .required
        .iter()
        .copied()
        .filter(|s| {
            !natural_sources(&ctx, *s, at.0 - r, at.1 - r, at.0 + r, at.1 + r)
                .iter()
                .any(|q| d2(*q, at) <= r * r)
        })
        .collect();
    let cands: Vec<Vec<(i64, i64)>> = missing
        .iter()
        .map(|s| node_candidates(wg, *s, at, p))
        .collect();
    let (owner, failed) = solve(&cands);
    if !failed.is_empty() {
        return Err(failed.iter().map(|i| missing[*i]).collect());
    }
    let mut out: Vec<Override> = owner
        .iter()
        .map(|(n, i)| Override {
            specialty: missing[*i],
            x: n.0,
            z: n.1,
        })
        .collect();
    out.sort();
    Ok(out)
}

type Node = (i64, i64);

/// 按编号依次分配，返回（格点，缺项下标）与无法分配的缺项下标。
fn solve(cands: &[Vec<Node>]) -> (Vec<(Node, usize)>, Vec<usize>) {
    let mut owner = Vec::new();
    let mut failed = Vec::new();
    for i in 0..cands.len() {
        if !assign(i, cands, &mut owner, &mut Vec::new()) {
            failed.push(i);
        }
    }
    (owner, failed)
}

/// 增广路径匹配：先试最近的空格点，被占时尝试为原占用者改派，每次寻找中同一格点最多访问一次。
fn assign(
    i: usize,
    cands: &[Vec<(i64, i64)>],
    owner: &mut Vec<((i64, i64), usize)>,
    seen: &mut Vec<(i64, i64)>,
) -> bool {
    for n in &cands[i] {
        if seen.contains(n) {
            continue;
        }
        seen.push(*n);
        match owner.iter().position(|(m, _)| m == n) {
            None => {
                owner.push((*n, i));
                return true;
            }
            Some(k) => {
                let prev = owner[k].1;
                if assign(prev, cands, owner, seen) {
                    // 原占用者已改派到别处，格点交给当前特产。
                    let slot = owner
                        .iter()
                        .position(|(m, o)| m == n && *o == prev)
                        .expect("占用记录仍在");
                    owner[slot].1 = i;
                    return true;
                }
            }
        }
    }
    false
}

/// 带保底的出生点：候选通过三项检查后，再要求保底规划成功。
pub fn find_spawn_guaranteed(
    wg: &WorldGen,
    preset: &SpawnPreset,
    g: &GuaranteePreset,
) -> Result<(Spawn, Vec<Override>), SpawnFailure> {
    find_spawn_guaranteed_with(wg, preset, g, 1, &SerialDispatch)
}

/// 通过宿主派发器搜索带保底的出生点，返回序号最小的通过者。
pub fn find_spawn_guaranteed_with(
    wg: &WorldGen,
    preset: &SpawnPreset,
    g: &GuaranteePreset,
    batch_size: usize,
    dispatch: &impl WorkDispatch,
) -> Result<(Spawn, Vec<Override>), SpawnFailure> {
    find_spawn_with_dispatch(wg, preset, batch_size, dispatch, |s| {
        if !g.near_ores.iter().all(|o| o.met(wg, (s.x, s.z))) {
            return Err(Reject::NoNearOre);
        }
        plan(wg, (s.x, s.z), g)
            .map(|mut p| {
                p.extend(crate::starter::plan(wg, (s.x, s.z), &g.starter_ores));
                (s, p)
            })
            .map_err(|_| Reject::NoSpecialty)
    })
}

impl WorldGen {
    /// 应用保存下来的保底记录。重载时直接复用，不重新规划。
    pub fn apply_guarantee(&mut self, overrides: Vec<Override>) {
        crate::starter::install(self, &overrides);
        let overrides = overrides
            .into_iter()
            .filter(|o| o.specialty < crate::starter::STARTER_BASE)
            .collect();
        self.insert_after("terrain", Box::new(GuaranteeStage { overrides }));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conflict_reassigns_earlier_specialty() {
        // 甲可选 A、B，乙只能选 A，A 更近：甲先占 A，乙到来时甲改派到 B，A 给乙。
        let (a, b) = ((100, 0), (200, 0));
        let (mut owner, failed) = solve(&[vec![a, b], vec![a]]);
        owner.sort();
        assert!(failed.is_empty());
        assert_eq!(owner, vec![(a, 1), (b, 0)]);
    }

    #[test]
    fn unique_competition_fails_without_partial_assignment_reported() {
        // B 是丙的唯一位置，甲、乙又只能竞争 A：无法全部满足。
        let (a, b) = ((100, 0), (200, 0));
        let (_, failed) = solve(&[vec![a, b], vec![a], vec![b]]);
        assert_eq!(failed, vec![2]);
        let (_, failed) = solve(&[vec![], vec![a]]);
        assert_eq!(failed, vec![0]);
    }
}
