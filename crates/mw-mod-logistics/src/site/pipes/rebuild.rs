//! 重建物品管线：只重扫受影响的分组，别的线留在原位，货物和时钟都不动。

use super::*;

impl Pipes {
    /// 有变化才重建，没变的线原样沿用，货物不动。返回放不下的在途货物。
    pub fn rebuild(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        containers: &mut Containers,
    ) -> Vec<Dropped> {
        self.rebuild_with_chests(world, conduits, factory, containers)
    }

    /// 同 [`Self::rebuild`]，允许宿主注入底座箱子存储。
    pub fn rebuild_with_chests<C: ChestAccess>(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &mut C,
    ) -> Vec<Dropped> {
        if !std::mem::take(&mut self.dirty) {
            return Vec::new();
        }
        let mut covered = self.node_covered(world, conduits, factory, chests);
        covered.extend(self.route_covered(world, conduits, factory, chests));
        let scope = std::mem::take(&mut self.scope);
        let Rescan { gone, fresh } = self.nets.rescan(scope, &self.cells, world, conduits);
        let mut chains = Vec::new();
        let mut branches = Vec::new();
        for head in fresh {
            let ends = WorldEnds {
                factory,
                chests,
                world,
            };
            match scan(
                world,
                conduits.blocks(),
                conduits.tags(),
                &ends,
                &WithArrows(conduits.arrows()),
                head,
            ) {
                Ok(chain) if self.chain_blocked(&chain, &covered, conduits) => {}
                Ok(chain) if !super::super::intact::chain_loaded(world, &chain) => {}
                Ok(chain) => chains.push((head, chain)),
                Err(Skipped::Branch(_)) => branches.push(head),
                Err(_) => {}
            }
        }
        let mut found: Vec<Run> = Vec::new();
        for (head, chain) in chains {
            let source = self.open_end(factory, chests, world, chain.source, chain.cells[0], true);
            let target = self.open_end(
                factory,
                chests,
                world,
                chain.target,
                *chain.cells.last().expect("非空管线"),
                false,
            );
            if let (Some((a, fa)), Some((b, fb))) = (source, target) {
                found.push(Run {
                    head,
                    fresh: true,
                    chain,
                    ends: (a, b),
                    faces: (fa, fb),
                });
            } else {
                self.nets.retry(head);
            }
        }
        let mut back = self.swap_runs(&gone, found, world, conduits, factory, chests);
        self.record_motor_slots(factory);
        self.apply_filters();
        back.extend(self.rebuild_trees(&gone, &branches, world, conduits, factory, chests));
        back.extend(self.rebuild_nodes(world, conduits, factory, chests));
        back.extend(self.rebuild_routes(world, conduits, factory, chests));
        back
    }

    // 停放着却再也接不上的货，和搬家时断开的线里的货。
    fn release_lines(&mut self, world: &World, conduits: &Conduits) -> Vec<Dropped> {
        let cells = &self.cells;
        let unseen = |p| track::unseen(cells, world, conduits, Family::ItemPipe, p);
        let mut back = std::mem::take(&mut self.cut);
        back.extend(transit::release(&mut self.parked, world, unseen));
        back
    }

    // 把作废分组的线换成新找到的线。一样的线或仅因区块卸载而未见矛盾的线留着，全都一样时线集不动。
    fn swap_runs<C: ChestAccess>(
        &mut self,
        gone: &BTreeSet<BlockPos>,
        found: Vec<Run>,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        chests: &mut C,
    ) -> Vec<Dropped> {
        let stale = track::positions(gone, &self.runs, |r| r.head);
        let shared = self.links.clone();
        let mut set = shared.write().unwrap_or_else(|e| e.into_inner());
        // 旧泵的状态先记下，新线按抽取管位置接着用。
        self.drive_state.extend(
            stale
                .iter()
                .filter_map(|&i| drive::drive_row(&self.runs[i], &set.items[i])),
        );
        let same = |run: &Run| {
            let i = self.runs.binary_search_by_key(&run.head, |r| r.head).ok()?;
            (self.runs[i] == *run && self.pump_fits(run, &set.items[i])).then_some(i)
        };
        let mut kept = BTreeSet::new();
        let mut added = Vec::new();
        for run in found {
            match same(&run) {
                Some(i) => {
                    kept.insert(i);
                }
                None => added.push(run),
            }
        }
        for &i in &kept {
            self.runs[i].fresh = true;
        }
        let is_end =
            |p| factory.machines.machine_at(p).is_some() || chests.is_chest_block(world, p);
        let end_alive = |end: End, pos: BlockPos| match end {
            End::Machine(id) => factory.machines.machine_at(pos) == Some(id),
            End::Chest(p, id) => p == pos && chests.chest_identity(p) == Some(id),
        };
        let blocked = |p| {
            self.specials.get(&p) == Some(&Special::Check) && conduits.arrows().get(p).is_none()
        };
        for &i in &stale {
            if kept.contains(&i) {
                continue;
            }
            let run = &self.runs[i];
            if !end_alive(run.ends.0, run.chain.source) || !end_alive(run.ends.1, run.chain.target)
            {
                continue;
            }
            if let Some(missing) =
                super::super::intact::chain_intact(world, conduits, &run.chain, &is_end, &blocked)
            {
                kept.insert(i);
                self.nets.keep(run.head, run.chain.cells.clone(), missing);
            }
        }
        if kept.len() == stale.len() && added.is_empty() {
            return self.release_lines(world, conduits);
        }
        let mut fresh = Vec::new();
        for run in added {
            let Some(mut link) = self.link_for(&run, factory) else {
                continue;
            };
            let mut state = self
                .parked
                .remove(&Route::of(&run.chain))
                .unwrap_or_else(|| link.line.capture());
            state.now_ms = factory.plant.now_ms();
            link.line.restore(state).expect("路径已匹配");
            fresh.push((run, link));
        }
        let mut back = self.release_lines(world, conduits);
        let (items, _) = set.replace(Vec::new(), Vec::new());
        let old = std::mem::take(&mut self.runs).into_iter().zip(items);
        let dead: Vec<usize> = stale.into_iter().filter(|i| !kept.contains(i)).collect();
        let (lines, retired) = track::splice(old, &dead, fresh, |(r, _)| r.head);
        for (run, mut link) in retired {
            give_back(world, factory, chests, &run, &mut link, &mut back);
        }
        let (runs, items) = lines.into_iter().unzip();
        self.runs = runs;
        set.replace(items, Vec::new());
        back
    }
}
