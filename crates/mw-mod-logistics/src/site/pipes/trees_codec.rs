//! 分叉管网的在途存档：按树的身份（源端、目标端、带档位的格子）存各线与岔口状态。
//!
//! 与直链的 `pipes_items` 分开存档，旧存档没有这一域也能读。读出的状态先停放，
//! 树在世界里重新出现时对得上就接着跑，对不上的货物交还调用方，不会消失。

use super::trees::{key_of, TreeKey};
use super::*;
use mw_logistics::belt::{LineState, SlotState};
use mw_logistics::net_tree::{End as TEnd, Tree};
use mw_logistics::tree_link::{ForkState, TreeState};
use mw_logistics::Stack;
use mw_runtime::{Reader, Writer};
use mw_world::BlockAccess;

const VERSION: u32 = 1;
/// 宽管一包最多这么多件，岔口缓冲一包。
const MAX_PACKET: u32 = 8;

/// 每条线每个槽位的口径限制：先是各格，两岔口相邻的空段用下游岔口格。
fn limits(tree: &Tree) -> Vec<Vec<(u32, u32)>> {
    let rule = |t: u8, wide: bool| {
        let m = Material {
            class: Class::Metal,
            tier: u32::from(t),
        };
        let r = TierRules.item_segment(m, if wide { Size::Wide } else { Size::Standard });
        (r.packet, r.service_ms)
    };
    tree.segments
        .iter()
        .map(|s| {
            let mut v: Vec<_> = s
                .tiers
                .iter()
                .zip(&s.wide)
                .map(|(&t, &w)| rule(t, w))
                .collect();
            if let (true, TEnd::Fork(f)) = (v.is_empty(), s.to) {
                let (t, w) = tree
                    .forks
                    .iter()
                    .find(|x| x.0 == f)
                    .map_or((0, false), |x| (x.1, x.2));
                v.push(rule(t, w));
            }
            v
        })
        .collect()
}

/// 停放的状态能不能原样放回这棵树：形状一致，每包不超口径。
pub(super) fn fits(tree: &Tree, state: &TreeState) -> bool {
    let want = limits(tree);
    let exits = |f: BlockPos| {
        tree.segments
            .iter()
            .filter(|s| s.from == mw_logistics::net_tree::Start::Fork(f))
            .count()
    };
    state.lines.len() == want.len()
        && state.forks.len() == tree.forks.len()
        && state.lines.iter().zip(&want).all(|(l, w)| {
            l.slots.len() == w.len()
                && l.slots.iter().zip(w).all(|(s, &(packet, service))| {
                    s.as_ref()
                        .is_none_or(|s| s.count > 0 && s.count <= packet && s.elapsed <= service)
                })
        })
        && state.forks.iter().zip(&tree.forks).all(|(f, &(p, _, _))| {
            f.held.is_none_or(|h| h.count > 0 && h.count <= MAX_PACKET)
                && f.choice.is_none_or(|c| c < exits(p))
        })
}

/// 状态里全部货物，交还调用方用。
pub(super) fn dropped(pos: BlockPos, state: &TreeState) -> Dropped {
    let mut items: Vec<(u32, u32)> = Vec::new();
    let mut add = |item: u32, count: u32| match items.iter_mut().find(|x| x.0 == item) {
        Some(x) => x.1 += count,
        None => items.push((item, count)),
    };
    for s in state.lines.iter().flat_map(|l| l.slots.iter().flatten()) {
        add(s.item, s.count);
    }
    for h in state.forks.iter().filter_map(|f| f.held) {
        add(h.item, h.count);
    }
    Dropped {
        pos,
        items,
        fluids: Vec::new(),
    }
}

fn put_state(
    w: &mut Writer,
    s: &TreeState,
    name: &dyn Fn(u32) -> Option<String>,
) -> Result<(), String> {
    w.u32(s.lines.len() as u32);
    for l in &s.lines {
        w.u64(l.now_ms).u32(l.slots.len() as u32);
        for slot in &l.slots {
            match slot {
                Some(s) => {
                    let key = name(s.item).ok_or("管中物品未登记")?;
                    w.u8(1).str(&key).u32(s.count).u32(s.elapsed);
                }
                None => {
                    w.u8(0);
                }
            }
        }
    }
    w.u32(s.forks.len() as u32);
    for f in &s.forks {
        match f.held {
            Some(h) => {
                let key = name(h.item).ok_or("岔口物品未登记")?;
                w.u8(1).str(&key).u32(h.count);
            }
            None => {
                w.u8(0);
            }
        }
        w.u32(f.choice.map_or(u32::MAX, |c| c as u32));
        w.u32(f.rotation.unwrap_or(u32::MAX));
    }
    Ok(())
}

fn get_state(r: &mut Reader<'_>, id: &dyn Fn(&str) -> Option<u32>) -> Result<TreeState, String> {
    let mut lines = Vec::new();
    for _ in 0..r.u32()? {
        let now_ms = r.u64()?;
        let mut slots = Vec::new();
        for _ in 0..r.u32()? {
            slots.push(match r.u8()? {
                0 => None,
                1 => Some(SlotState {
                    item: id(r.str()?).ok_or("无法还原管中物品")?,
                    count: r.u32()?,
                    elapsed: r.u32()?,
                }),
                _ => return Err("无效的分叉管槽位".into()),
            });
        }
        lines.push(LineState {
            whitelist: Vec::new(),
            slots,
            now_ms,
        });
    }
    let mut forks = Vec::new();
    for _ in 0..r.u32()? {
        let held = match r.u8()? {
            0 => None,
            1 => Some(Stack {
                item: id(r.str()?).ok_or("无法还原岔口物品")?,
                count: r.u32()?,
            }),
            _ => return Err("无效的岔口缓冲".into()),
        };
        let some = |v: u32| (v != u32::MAX).then_some(v);
        forks.push(ForkState {
            held,
            choice: some(r.u32()?).map(|c| c as usize),
            rotation: some(r.u32()?),
        });
    }
    Ok(TreeState { lines, forks })
}

impl Pipes {
    /// 保存全部分叉管网的在途货物：在跑的和还在等区块的。
    pub fn save_trees(&self, name: impl Fn(u32) -> Option<String>) -> Result<Vec<u8>, String> {
        let set = self.trees.set.read().unwrap_or_else(|e| e.into_inner());
        let mut rows: BTreeMap<TreeKey, TreeState> = self.trees.parked.clone();
        for (run, link) in self.trees.runs.iter().zip(&set.items) {
            rows.insert(key_of(&run.tree), link.capture());
        }
        let mut w = Writer::new();
        w.u32(VERSION).u32(rows.len() as u32);
        for ((source, targets, cells), state) in &rows {
            w.pos(*source).u32(targets.len() as u32);
            for t in targets {
                w.pos(*t);
            }
            w.u32(cells.len() as u32);
            for (p, t) in cells {
                w.pos(*p).u8(*t);
            }
            put_state(&mut w, state, &name)?;
        }
        Ok(w.finish())
    }

    /// 树因部分区块卸载而未被重扫出来时，只要已载入部分未见矛盾就原样保留。
    pub(super) fn keep_unloaded_trees<C: ChestAccess>(
        &mut self,
        stale: &[usize],
        kept: &mut BTreeSet<usize>,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &C,
    ) {
        let is_end =
            |p| factory.machines.machine_at(p).is_some() || chests.is_chest_block(world, p);
        let end_alive = |end: End, pos: BlockPos| match end {
            End::Machine(id) => factory.machines.machine_at(pos) == Some(id),
            End::Chest(p, id) => p == pos && chests.chest_identity(p) == Some(id),
        };
        for &i in stale {
            if kept.contains(&i) {
                continue;
            }
            let run = &self.trees.runs[i];
            let targets = mw_logistics::tree_link::TreeLink::target_cells(&run.tree);
            let alive = std::iter::once(run.tree.source)
                .chain(targets)
                .zip(&run.ends)
                .all(|(pos, &end)| end_alive(end, pos));
            if !alive {
                continue;
            }
            if let Some(missing) =
                super::super::intact::tree_intact(world, conduits, &run.tree, &is_end)
            {
                kept.insert(i);
                self.nets.keep(run.head, run.tree.cells.clone(), missing);
            }
        }
    }

    /// 停放的状态里，整棵树都已载入却没人认领的，货物交还调用方。
    pub(super) fn release_parked(&mut self, world: &World, conduits: &Conduits) -> Vec<Dropped> {
        let mut back = Vec::new();
        let cells = &self.cells;
        let unseen = |p| track::unseen(cells, world, conduits, Family::ItemPipe, p);
        self.trees.parked.retain(|key, state| {
            let loaded = [key.0]
                .iter()
                .chain(&key.1)
                .chain(key.2.iter().map(|(p, _)| p))
                .all(|&p| world.block(p).is_some());
            if loaded && key.2.iter().any(|(p, _)| unseen(*p)) {
                return true;
            }
            if loaded {
                back.push(dropped(key.0, state));
            }
            !loaded
        });
        back.retain(|d| !d.items.is_empty());
        back
    }

    /// 须在区块加载之前调用。读出的状态先停放，树出现时按身份取走。
    pub fn load_trees(
        &mut self,
        bytes: &[u8],
        id: impl Fn(&str) -> Option<u32>,
    ) -> Result<(), String> {
        if !self.trees.runs.is_empty() {
            return Err("活动分叉管网不能重复载入".into());
        }
        let mut r = Reader::new(bytes);
        if r.u32()? != VERSION {
            return Err("不支持的分叉管网存档版本".into());
        }
        let mut parked = BTreeMap::new();
        for _ in 0..r.u32()? {
            let source = r.pos()?;
            let mut targets = Vec::new();
            for _ in 0..r.u32()? {
                targets.push(r.pos()?);
            }
            let mut cells = Vec::new();
            for _ in 0..r.u32()? {
                cells.push((r.pos()?, r.u8()?));
            }
            parked.insert((source, targets, cells), get_state(&mut r, &id)?);
        }
        if !r.is_empty() {
            return Err("分叉管网存档有多余字节".into());
        }
        self.trees.parked = parked;
        Ok(())
    }
}
