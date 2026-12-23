//! 重力方块与需支撑方块的待查队列，规则移植自 `mw_world::gravity` 与 `mw_world::support`。
//!
//! 两个队列都按 y 从低到高处理：重力队列在 [`FallMode::Grid`] 下把本步产生的待查格延后到步末并回，
//! 每个重力方块每步最多落一格，整根沙柱每步一起下移一格；在 [`FallMode::Bodies`] 下把整簇悬空的
//! 重力方块移交给宿主（[`FallOut::loose`]），不直接修改格子；支撑队列自下而上依次掉落。

use crate::cells::{arr, Cells, Pos};
use mw_world::support::supports;
use mw_world::{coord, support_face, BlockId, BlockPos, Coord, Face, AIR, CHUNK_SIZE};
use std::collections::{BTreeSet, VecDeque};

/// 队列键：`(y, x, z)`。
type Key = (Coord, Coord, Coord);

/// 单个待移交悬空连通簇的格子数上限（与车队单簇上限保持一致）。
const MAX_CLUSTER: usize = 4096;

/// 重力方块下落模式。不写入存档，由宿主每次启动时设置。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FallMode {
    /// 逐格下落（默认，也是宿主刚体交接失败时的兜底规则）。
    #[default]
    Grid,
    /// 将整簇悬空的重力方块输出到 [`crate::Proposed::loose`]，由宿主交给刚体物理处理。
    Bodies,
}

fn key(p: BlockPos) -> Key {
    (p.y, p.x, p.z)
}

pub(crate) fn key_of(p: Pos) -> Key {
    (p[1], p[0], p[2])
}

pub(crate) fn pos_of(k: Key) -> Pos {
    [k.1, k.0, k.2]
}

fn at(k: Key) -> BlockPos {
    BlockPos::new(k.1, k.0, k.2)
}

enum Cluster {
    Floating(Vec<(Pos, BlockId)>),
    Supported,
    TooBig,
}

/// 从 `start` 按 6 邻接收集同为重力方块、且未在 `handed` / `grid_only` 中的连通簇，
/// 并校验整簇正下方是否全部为本簇、空气或液体。
fn collect_cluster(
    cells: &Cells,
    start: BlockPos,
    handed: &BTreeSet<Key>,
    grid_only: &BTreeSet<Key>,
) -> Cluster {
    let reg = cells.reg();
    let mut seen = BTreeSet::new();
    let mut queue = VecDeque::new();
    seen.insert(key(start));
    queue.push_back(start);
    let mut out = Vec::new();
    while let Some(pos) = queue.pop_front() {
        let Some(block) = cells
            .block(pos)
            .filter(|&b| reg.def(b).is_some_and(|d| d.falling))
        else {
            continue;
        };
        out.push((arr(pos), block));
        if out.len() > MAX_CLUSTER {
            return Cluster::TooBig;
        }
        for f in Face::ALL {
            let n = pos.neighbor(f);
            let nk = key(n);
            let is_falling = cells
                .block(n)
                .is_some_and(|b| reg.def(b).is_some_and(|d| d.falling));
            if is_falling && !handed.contains(&nk) && !grid_only.contains(&nk) && seen.insert(nk) {
                queue.push_back(n);
            }
        }
    }
    for &(p, _) in &out {
        let below = BlockPos::new(p[0], p[1] - 1, p[2]);
        if seen.contains(&key(below)) {
            continue;
        }
        let Some(under) = cells.block(below) else {
            return Cluster::Supported;
        };
        if under != AIR && !reg.is_liquid(under) {
            return Cluster::Supported;
        }
    }
    out.sort_unstable_by_key(|&(p, _)| p);
    Cluster::Floating(out)
}

/// 一个下落步的结果。
#[derive(Default)]
pub(crate) struct FallOut {
    /// 本步改变的格子。
    pub(crate) changed: Vec<BlockPos>,
    /// 碎掉或掉落的方块，原位置已写成空气，由宿主换成物品。
    pub(crate) broke: Vec<(Pos, BlockId)>,
    /// `Bodies` 模式下本步移交给宿主的悬空重力方块连通簇。
    pub(crate) loose: Vec<Vec<(Pos, BlockId)>>,
}

/// 待查格。`mode`、`handed`、`grid_only` 不写入存档。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct FallQueue {
    pub(crate) mode: FallMode,
    pub(crate) gravity: BTreeSet<Key>,
    pub(crate) support: BTreeSet<Key>,
    pub(crate) handed: BTreeSet<Key>,
    pub(crate) grid_only: BTreeSet<Key>,
}

impl FallQueue {
    fn notice_support(&mut self, pos: BlockPos) {
        self.support.insert(key(pos));
        for f in Face::ALL {
            self.support.insert(key(pos.neighbor(f)));
        }
    }

    /// 一个下落步：仅处理 `active` 内的重力格与支撑格，范围外的原样留在队列中。
    pub(crate) fn step_in(
        &mut self,
        cells: &mut Cells,
        gravity: usize,
        support: usize,
        active: Option<&BTreeSet<Pos>>,
    ) -> FallOut {
        let mut out = FallOut::default();
        self.step_gravity(cells, gravity, active, &mut out);
        self.step_support(cells, support, active, &mut out);
        out
    }

    fn pop_first_active(
        queue: &mut BTreeSet<Key>,
        active: Option<&BTreeSet<Pos>>,
        skipped: &mut Vec<Key>,
    ) -> Option<Key> {
        while let Some(k) = queue.pop_first() {
            if active
                .is_none_or(|set| set.contains(&pos_of(k).map(|c| c.div_euclid(coord(CHUNK_SIZE)))))
            {
                return Some(k);
            }
            skipped.push(k);
        }
        None
    }

    fn step_gravity(
        &mut self,
        cells: &mut Cells,
        budget: usize,
        active: Option<&BTreeSet<Pos>>,
        out: &mut FallOut,
    ) {
        let reg = cells.reg();
        let mut skipped = Vec::new();
        let mut next = BTreeSet::new();
        for _ in 0..budget {
            let Some(k) = Self::pop_first_active(&mut self.gravity, active, &mut skipped) else {
                break;
            };
            let pos = at(k);
            let Some(block) = cells
                .block(pos)
                .filter(|&b| reg.def(b).is_some_and(|d| d.falling))
            else {
                self.handed.remove(&k);
                self.grid_only.remove(&k);
                continue;
            };
            let below = pos.offset([0, -1, 0]);
            let Some(under) = cells.block(below) else {
                continue;
            };
            let use_grid = self.mode == FallMode::Grid || self.grid_only.contains(&k);
            if !use_grid && self.handed.contains(&k) {
                continue;
            }
            if under == AIR || reg.is_liquid(under) {
                if use_grid {
                    cells.set(below, block);
                    cells.set(pos, AIR);
                    out.changed.extend([pos, below]);
                    if self.grid_only.remove(&k) {
                        self.grid_only.insert(key(below));
                    }
                    next.insert(key(below));
                    next.insert(key(pos.offset([0, 1, 0])));
                } else {
                    match collect_cluster(cells, pos, &self.handed, &self.grid_only) {
                        Cluster::Floating(cluster) => {
                            for &(p, _) in &cluster {
                                self.handed.insert(key_of(p));
                            }
                            out.loose.push(cluster);
                        }
                        Cluster::Supported => {}
                        Cluster::TooBig => {
                            // 超过单簇上限时直接让该格走逐格兜底，避免悬空卡死。
                            cells.set(below, block);
                            cells.set(pos, AIR);
                            out.changed.extend([pos, below]);
                            self.grid_only.insert(key(below));
                            next.insert(key(below));
                            next.insert(key(pos.offset([0, 1, 0])));
                        }
                    }
                }
            } else if !supports(reg, under) {
                cells.set(pos, AIR);
                out.changed.push(pos);
                out.broke.push((arr(pos), block));
                self.handed.remove(&k);
                self.grid_only.remove(&k);
                next.insert(key(pos.offset([0, 1, 0])));
            } else {
                self.grid_only.remove(&k);
            }
        }
        // 本步产生的待查格在循环结束后才并回，确保每个重力方块每个下落步最多落一格；
        // 只保留当前仍是重力方块的格子，避免空气格占用后续步的预算。
        for k in next {
            if cells
                .block(at(k))
                .is_some_and(|b| reg.def(b).is_some_and(|d| d.falling))
            {
                self.gravity.insert(k);
            }
        }
        self.gravity.extend(skipped);
    }

    fn step_support(
        &mut self,
        cells: &mut Cells,
        budget: usize,
        active: Option<&BTreeSet<Pos>>,
        out: &mut FallOut,
    ) {
        let reg = cells.reg();
        let mut skipped = Vec::new();
        for _ in 0..budget {
            let Some(k) = Self::pop_first_active(&mut self.support, active, &mut skipped) else {
                break;
            };
            let pos = at(k);
            let Some(block) = cells
                .block(pos)
                .filter(|&b| reg.def(b).is_some_and(|d| d.needs_support))
            else {
                continue;
            };
            let Some(under) = cells.block(pos.neighbor(support_face(reg, block))) else {
                continue;
            };
            if !supports(reg, under) {
                cells.set(pos, reg.submerged_in(block).unwrap_or(AIR));
                out.changed.push(pos);
                out.broke.push((arr(pos), block));
                self.notice_support(pos);
            }
        }
        self.support.extend(skipped);
    }
}
