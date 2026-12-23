//! 分叉管网在世界里的接线：把 `scan_tree` 扫出的树建成 `TreeLink`，挂到工厂时钟上。
//!
//! 直链仍由 `pipes.rs` 管；扫描遇到岔口（`Skipped::Branch`）的格子交到这里。重建规则
//! 与直链一致：端点和路径没变的树原样沿用，变了就把在途货物退回源端，放不下的交还调用方。
//! 分拣名单（`lists.rs`）在每次重建后落到各岔口的出口上。存档见 `trees_codec.rs`。

use super::*;
use mw_logistics::net_tree::{scan_tree, Start, Tree};
use mw_logistics::tree_link::{TreeLink, TreeState};
use mw_logistics::tree_set::{SharedTrees, TreeSet};
use mw_world::BlockAccess;

/// 一棵树的身份：源端、各目标端和带档位的全部格子，换了任何一项都算另一棵。
pub(super) type TreeKey = (BlockPos, Vec<BlockPos>, Vec<(BlockPos, u8)>);

/// 一棵在跑的树和它接的两端。
pub(super) struct TreeRun {
    /// 所在分组的身份，树按它升序排。
    pub(super) head: BlockPos,
    /// 这次重建碰过，设置要重新落一遍。
    pub(super) fresh: bool,
    pub(super) key: TreeKey,
    /// 第 0 项是源端，其余按 `TreeLink::target_cells` 的顺序。
    pub(super) ends: Vec<End>,
    pub(super) tree: Tree,
    src: Shared<dyn ItemStore>,
}

/// 世界里全部分叉管网。
pub(super) struct Trees {
    pub(super) set: Shared<TreeSet>,
    pub(super) runs: Vec<TreeRun>,
    /// 读档停放的状态，等区块载入、树重新出现时取走。
    pub(super) parked: BTreeMap<TreeKey, TreeState>,
}

impl Trees {
    pub(super) fn new(factory: &mut Factory, set: Shared<TreeSet>) -> Self {
        factory.plant.add_client(Box::new(SharedTrees(set.clone())));
        Self {
            set,
            runs: Vec::new(),
            parked: BTreeMap::new(),
        }
    }
}

/// 树的身份。档位字节最高位表示宽管，与直链路线一致。
pub(super) fn key_of(tree: &Tree) -> TreeKey {
    let mut cells: Vec<(BlockPos, u8)> = tree
        .segments
        .iter()
        .flat_map(|s| {
            s.cells
                .iter()
                .zip(&s.tiers)
                .zip(&s.wide)
                .map(|((&p, &t), &w)| (p, if w { t | transit::WIDE_BIT } else { t }))
        })
        .chain(
            tree.forks
                .iter()
                .map(|&(p, t, w)| (p, if w { t | transit::WIDE_BIT } else { t })),
        )
        .collect();
    cells.sort_unstable_by_key(|(p, _)| (p.x, p.y, p.z));
    (tree.source, TreeLink::target_cells(tree), cells)
}

/// 树的每一格和六个邻格都已加载。只加载一半时，没加载的出口会让出口编号整体错位，
/// 按序号记的分拣名单就落到别的出口上；等剩下的区块加载（会触发重建）再建。
fn fully_loaded(world: &World, tree: &Tree) -> bool {
    let loaded = |p: BlockPos| world.block(p).is_some();
    let around = |c: BlockPos| super::drive::neighbours(c).into_iter().all(loaded);
    tree.cells.iter().all(|&c| loaded(c) && around(c))
}

impl Pipes {
    /// 重建分叉管网。`gone` 是作废的分组，`heads` 是新分组里带岔口的。返回放不下的在途货物。
    pub(super) fn rebuild_trees<C: ChestAccess>(
        &mut self,
        gone: &BTreeSet<BlockPos>,
        heads: &[BlockPos],
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &mut C,
    ) -> Vec<Dropped> {
        let mut found = Vec::new();
        for &group in heads {
            let ends = WorldEnds {
                factory,
                chests: &*chests,
                world,
            };
            let Ok(tree) = scan_tree(world, conduits.blocks(), conduits.tags(), &ends, group)
            else {
                continue;
            };
            if !fully_loaded(world, &tree) {
                continue;
            }
            found.push((group, tree));
        }
        let mut built = Vec::new();
        for (group, tree) in found {
            let Some(&head) = tree
                .segments
                .iter()
                .find(|s| s.from == Start::Root)
                .and_then(|s| s.cells.first())
            else {
                continue;
            };
            let Some((src_end, src)) =
                self.open_end(factory, chests, world, tree.source, head, true)
            else {
                self.nets.retry(group);
                continue;
            };
            let (mut ends, mut faces) = (vec![src_end], Vec::new());
            for seg in &tree.segments {
                let mw_logistics::net_tree::End::Target(t) = seg.to else {
                    continue;
                };
                let Some(&tail) = seg.cells.last() else {
                    continue;
                };
                if let Some((e, f)) = self.open_end(factory, chests, world, t, tail, false) {
                    ends.push(e);
                    faces.push(f);
                } else {
                    self.nets.retry(group);
                }
            }
            if faces.len() + 1 == ends.len() && ends.len() > 1 {
                built.push((group, tree, ends, src, faces));
            }
        }
        let stale = track::positions(gone, &self.trees.runs, |r| r.head);
        let shared = self.trees.set.clone();
        let mut set = shared.write().unwrap_or_else(|e| e.into_inner());
        // 每次重建都记下全部树的泵：剪掉支路后直链先建，用的是上次记下的状态。
        self.drive_state.extend(
            (self.trees.runs.iter().zip(&set.items))
                .filter_map(|(run, link)| super::tree_settings::drive_row(run, link)),
        );
        let now = factory.plant.now_ms();
        let (mut kept, mut fresh, mut back) = (BTreeSet::new(), Vec::new(), Vec::new());
        for (head, tree, ends, src, faces) in built {
            let key = key_of(&tree);
            let runs = &mut self.trees.runs;
            if let Ok(i) = runs.binary_search_by_key(&head, |r| r.head) {
                if runs[i].key == key && runs[i].ends == ends {
                    runs[i].fresh = true;
                    kept.insert(i);
                    continue;
                }
            }
            if let Some(link) = self.new_tree(&tree, &key, &src, faces, now, &mut back) {
                let run = TreeRun {
                    head,
                    fresh: true,
                    key,
                    ends,
                    tree,
                    src,
                };
                fresh.push((run, link));
            }
        }
        self.keep_unloaded_trees(&stale, &mut kept, world, conduits, factory, chests);
        back.extend(self.release_parked(world));
        let mut retired = Vec::new();
        if kept.len() < stale.len() || !fresh.is_empty() {
            let old = std::mem::take(&mut self.trees.runs)
                .into_iter()
                .zip(set.replace(Vec::new()));
            let dead: Vec<usize> = stale.into_iter().filter(|i| !kept.contains(i)).collect();
            let (lines, out) = track::splice(old, &dead, fresh, |(r, _)| r.head);
            retired = out;
            let (runs, links) = lines.into_iter().unzip();
            self.trees.runs = runs;
            set.replace(links);
        }
        drop(set);
        for (run, mut link) in retired {
            // 源箱子已经拆掉：它的存储没人认领了，货物不能退进去，要交给调用方。
            // 还在的箱子重新接一次，按现在的权限退货。
            let mut src = run.src.clone();
            let alive = match run.ends[0] {
                End::Chest(pos, id) if chests.chest_identity(pos) == Some(id) => {
                    let head = super::tree_settings::head_of(&run).unwrap_or(pos);
                    let now = crate::site::endpoint::open(chests, world, pos, head);
                    src = now.filter(|n| n.0 == id).map_or(src, |n| n.1);
                    true
                }
                End::Chest(..) => false,
                End::Machine(_) => true,
            };
            for stack in link.drain() {
                let taken = if alive {
                    src.write().unwrap_or_else(|e| e.into_inner()).give(stack)
                } else {
                    0
                };
                if taken < stack.count {
                    back.push(Dropped {
                        pos: run.key.0,
                        items: vec![(stack.item, stack.count - taken)],
                        fluids: Vec::new(),
                    });
                }
            }
        }
        self.apply_lists();
        self.apply_tree_settings(factory);
        back
    }

    /// 新建一棵树。读档停放的状态对得上就接上，对不上的货物交还调用方。
    fn new_tree(
        &mut self,
        tree: &Tree,
        key: &TreeKey,
        src: &Shared<dyn ItemStore>,
        faces: Vec<Shared<dyn ItemStore>>,
        now: u64,
        back: &mut Vec<Dropped>,
    ) -> Option<TreeLink> {
        let mut link = TreeLink::new(tree, src.clone(), faces).ok()?;
        let mut state = link.capture();
        if let Some(saved) = self.trees.parked.remove(key) {
            if super::trees_codec::fits(tree, &saved) {
                state = saved;
            } else {
                back.push(super::trees_codec::dropped(key.0, &saved));
            }
        }
        for line in &mut state.lines {
            line.now_ms = now;
        }
        link.restore(state).ok()?;
        Some(link)
    }

    /// 停放的状态里，整棵树都已载入却没人认领的，货物交还调用方。
    fn release_parked(&mut self, world: &World) -> Vec<Dropped> {
        let mut back = Vec::new();
        self.trees.parked.retain(|key, state| {
            let loaded = [key.0]
                .iter()
                .chain(&key.1)
                .chain(key.2.iter().map(|(p, _)| p))
                .all(|&p| world.block(p).is_some());
            if loaded {
                back.push(super::trees_codec::dropped(key.0, state));
            }
            !loaded
        });
        back.retain(|d| !d.items.is_empty());
        back
    }

    /// 把分拣名单落到各岔口的出口上；出口段里有过滤管时一并算进去（见 `tree_settings.rs`）。
    pub(super) fn apply_lists(&mut self) {
        let Self {
            trees,
            lists,
            filters,
            ..
        } = self;
        let mut set = trees.set.write().unwrap_or_else(|e| e.into_inner());
        let lines = trees.runs.iter().zip(set.items.iter_mut());
        for (run, link) in lines.filter(|(r, _)| r.fresh) {
            for &(fork, _, _) in &run.tree.forks {
                let exits = run
                    .tree
                    .segments
                    .iter()
                    .filter(|s| s.from == Start::Fork(fork))
                    .count();
                for exit in 0..exits {
                    let list =
                        super::tree_settings::exit_list(&run.tree, lists, filters, fork, exit);
                    link.set_exit_list(fork, exit, list);
                }
            }
        }
    }

    /// 在跑的分叉管网数。
    pub fn tree_count(&self) -> usize {
        self.trees.runs.len()
    }
}
