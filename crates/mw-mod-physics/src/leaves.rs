//! 树叶原木支撑检查与分批自然枯萎队列。
//!
//! 规则：
//! - 只认 `base:log` 与 `base:log_*` 为树木支撑；木板、石头等普通方块不提供支撑。
//! - 只对 `base:leaves` 与 `base:leaves_*` 做连通检查与枯萎；垂藤（`base:leaf_vine`）不参与。
//! - 有界六邻接 BFS 距离上限为 [`MAX_LEAF_DIST`]（6 格），覆盖全部九种自然树形
//!   （包括最大冠幅 6 步的伞冠树 `Canopy` 与 2×2 树干巨树）及树苗长成的树。
//! - 失去支撑后按游戏下落步（每步 60 ms）分批错开到期：首批延迟 [`LEAF_FIRST_DELAY_STEPS`] 步
//!   （600 ms），并在 [`LEAF_STAGGER_STEPS`] 步（2400 ms）窗口内按坐标哈希分散到期。
//! - 依赖的相邻区块未加载时延后 [`LEAF_DEFER_STEPS`] 步复查，不把未加载区域当作空气；
//!   区块卸载时不丢弃待枯萎记录，重新加载后继续按游戏时间推进。

use crate::cells::{arr, bp, Cells, Pos};
use mw_runtime::{Reader, Writer};
use mw_world::{BlockId, BlockPos, BlockRegistry, Face, AIR};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

/// 树叶到原木的有界六邻接检查距离（覆盖全部九种自然树形）。
pub const MAX_LEAF_DIST: u32 = 6;
/// 失去原木支撑后，首批树叶开始枯萎前的等待步数（10 × 60 ms = 600 ms）。
pub const LEAF_FIRST_DELAY_STEPS: u64 = 10;
/// 枯萎到期时间的坐标散开窗口（40 × 60 ms = 2400 ms，总清理时限约 3 s）。
pub const LEAF_STAGGER_STEPS: u64 = 40;
/// 邻近区块尚未加载时延后复查的步数（10 × 60 ms = 600 ms）。
pub const LEAF_DEFER_STEPS: u64 = 10;
/// 每个下落步最多处理的待枯萎树叶格数。
pub const LEAF_BUDGET: usize = 64;
/// v1 物理存档里树叶枯萎段的标记字节（与流体类别编号不冲突）。
pub(crate) const LEAVES_TAG: u8 = 0xFE;

/// 方块是否为提供树木支撑的原木。
pub(crate) fn is_log(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id)
        .is_some_and(|d| d.name == "base:log" || d.name.starts_with("base:log_"))
}

/// 方块是否为参与原木支撑检查与自然枯萎的树叶（不含垂藤）。
pub(crate) fn is_leaf(reg: &dyn BlockRegistry, id: BlockId) -> bool {
    reg.def(id)
        .is_some_and(|d| d.name == "base:leaves" || d.name.starts_with("base:leaves_"))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Support {
    Supported,
    Unsupported,
    Pending,
}

/// 一格待处理树叶的计划：`scheduled = false` 表示因邻近区块未加载而暂缓判定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct LeafEntry {
    pub(crate) due_step: u64,
    pub(crate) scheduled: bool,
}

/// 待复查与待枯萎树叶队列。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct LeafQueue {
    pub(crate) entries: BTreeMap<Pos, LeafEntry>,
}

fn stagger(pos: Pos) -> u64 {
    let h = pos.iter().fold(0x9e37_79b9_7f4a_7c15_u64, |acc, &v| {
        (acc ^ u64::from(v as u32)).wrapping_mul(0xbf58_476d_1ce4_e5b9)
    });
    ((h >> 32) ^ h) % LEAF_STAGGER_STEPS
}

fn check_support(cells: &Cells, start: BlockPos) -> Support {
    let reg = cells.reg();
    let mut visited = BTreeSet::new();
    let mut queue = VecDeque::new();
    let s = arr(start);
    visited.insert(s);
    queue.push_back((start, 0u32));
    let mut saw_unloaded = false;
    while let Some((pos, dist)) = queue.pop_front() {
        if dist >= MAX_LEAF_DIST {
            continue;
        }
        for face in Face::ALL {
            let next = pos.neighbor(face);
            let Some(block) = cells.block(next) else {
                saw_unloaded = true;
                continue;
            };
            if is_log(reg, block) {
                return Support::Supported;
            }
            if is_leaf(reg, block) && visited.insert(arr(next)) {
                queue.push_back((next, dist + 1));
            }
        }
    }
    if saw_unloaded {
        Support::Pending
    } else {
        Support::Unsupported
    }
}

impl LeafQueue {
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn due(&self) -> Option<u64> {
        self.entries.values().map(|e| e.due_step).min()
    }

    /// 吸收一批已写入 `cells` 的变动格，局部复查受影响的树叶连通区。
    pub(crate) fn observe(&mut self, cells: &Cells, changed: &[BlockPos], fall_steps: u64) {
        let reg = cells.reg();
        let mut queue = VecDeque::new();
        let mut seen: BTreeMap<Pos, u32> = BTreeMap::new();
        let mut push = |queue: &mut VecDeque<(BlockPos, u32)>, p: BlockPos, dist: u32| {
            let key = arr(p);
            if seen.get(&key).is_none_or(|&d| dist < d) {
                seen.insert(key, dist);
                queue.push_back((p, dist));
            }
        };
        for &p in changed {
            let key = arr(p);
            match cells.block(p) {
                Some(b) if is_leaf(reg, b) => push(&mut queue, p, 0),
                Some(_) => {
                    self.entries.remove(&key);
                }
                None => {}
            }
            for face in Face::ALL {
                let n = p.neighbor(face);
                if cells.block(n).is_some_and(|b| is_leaf(reg, b)) {
                    push(&mut queue, n, 1);
                }
            }
        }
        while let Some((p, dist)) = queue.pop_front() {
            if dist >= MAX_LEAF_DIST {
                continue;
            }
            for face in Face::ALL {
                let n = p.neighbor(face);
                if cells.block(n).is_some_and(|b| is_leaf(reg, b)) {
                    push(&mut queue, n, dist + 1);
                }
            }
        }
        for pos in seen.into_keys() {
            self.recheck(cells, pos, fall_steps);
        }
    }

    fn defer(&mut self, pos: Pos, fall_steps: u64) {
        self.entries.insert(
            pos,
            LeafEntry {
                due_step: fall_steps.saturating_add(LEAF_DEFER_STEPS),
                scheduled: false,
            },
        );
    }

    fn recheck(&mut self, cells: &Cells, pos: Pos, fall_steps: u64) {
        match check_support(cells, bp(pos)) {
            Support::Supported => {
                self.entries.remove(&pos);
            }
            Support::Pending => self.defer(pos, fall_steps),
            Support::Unsupported => {
                let due = fall_steps
                    .saturating_add(LEAF_FIRST_DELAY_STEPS)
                    .saturating_add(stagger(pos));
                self.entries
                    .entry(pos)
                    .and_modify(|e| {
                        if !e.scheduled {
                            *e = LeafEntry {
                                due_step: due,
                                scheduled: true,
                            };
                        }
                    })
                    .or_insert(LeafEntry {
                        due_step: due,
                        scheduled: true,
                    });
            }
        }
    }

    /// 执行一个下落步内位于 `active` 的树叶枯萎检查，返回 `(改变位置, 自然枯萎的树叶)`。
    pub(crate) fn step_in(
        &mut self,
        cells: &mut Cells,
        fall_steps: u64,
        budget: usize,
        active: Option<&BTreeSet<Pos>>,
    ) -> (Vec<BlockPos>, Vec<(Pos, BlockId)>) {
        let mut ready: Vec<(u64, Pos, LeafEntry)> = self
            .entries
            .iter()
            .filter(|(&p, e)| {
                e.due_step <= fall_steps
                    && active.is_none_or(|set| {
                        set.contains(&p.map(|c| c.div_euclid(mw_world::CHUNK_SIZE)))
                    })
            })
            .map(|(&p, &e)| (e.due_step, p, e))
            .collect();
        ready.sort_unstable_by_key(|&(d, p, _)| (d, p));
        ready.truncate(budget);
        let reg = cells.reg();
        let mut changed = Vec::new();
        let mut decayed = Vec::new();
        for (_, pos, entry) in ready {
            self.entries.remove(&pos);
            let at = bp(pos);
            let Some(block) = cells.block(at) else {
                // 区块暂未加载：保留待处理记录，加载后继续结算。
                self.defer(pos, fall_steps);
                continue;
            };
            if !is_leaf(reg, block) {
                continue;
            }
            match check_support(cells, at) {
                Support::Supported => {}
                Support::Pending => self.defer(pos, fall_steps),
                Support::Unsupported if !entry.scheduled => {
                    let due = fall_steps
                        .saturating_add(LEAF_FIRST_DELAY_STEPS)
                        .saturating_add(stagger(pos));
                    self.entries.insert(
                        pos,
                        LeafEntry {
                            due_step: due,
                            scheduled: true,
                        },
                    );
                }
                Support::Unsupported => {
                    cells.set(at, AIR);
                    changed.push(at);
                    decayed.push((pos, block));
                }
            }
        }
        (changed, decayed)
    }

    /// 队列为空时不写任何字节，保持既有存档兼容。
    pub(crate) fn encode(&self, w: &mut Writer) {
        if self.entries.is_empty() {
            return;
        }
        w.u8(LEAVES_TAG).u32(self.entries.len() as u32);
        for (p, e) in &self.entries {
            w.i32(p[0])
                .i32(p[1])
                .i32(p[2])
                .u64(e.due_step)
                .u8(u8::from(e.scheduled));
        }
    }

    pub(crate) fn decode(r: &mut Reader) -> Result<Self, String> {
        let n = r.u32()?;
        let mut entries = BTreeMap::new();
        let mut prev: Option<Pos> = None;
        for _ in 0..n {
            let p = [r.i32()?, r.i32()?, r.i32()?];
            if prev.is_some_and(|q| q >= p) {
                return Err("待枯萎树叶未严格升序".into());
            }
            prev = Some(p);
            let due_step = r.u64()?;
            let scheduled = match r.u8()? {
                0 => false,
                1 => true,
                _ => return Err("待枯萎树叶标记无效".into()),
            };
            entries.insert(
                p,
                LeafEntry {
                    due_step,
                    scheduled,
                },
            );
        }
        Ok(Self { entries })
    }
}
