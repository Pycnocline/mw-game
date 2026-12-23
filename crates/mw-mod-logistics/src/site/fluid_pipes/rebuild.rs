//! 重建流体管线：只重扫受影响的分组，别的线留在原位，液体和时钟都不动。

use super::*;

impl FluidPipes {
    /// 有变化才重建，没变的线原样沿用。返回放不下的在途液体。
    pub fn rebuild(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        containers: &mut Containers,
    ) -> Vec<Dropped> {
        self.rebuild_with_tanks(world, conduits, factory, containers.tanks())
    }

    /// 同 [`Self::rebuild`]，直接借用储罐表而不依赖箱子存储。
    pub fn rebuild_with_tanks(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        tanks_store: &mut crate::site::tanks::Tanks,
    ) -> Vec<Dropped> {
        if !std::mem::take(&mut self.dirty) {
            return Vec::new();
        }
        let scope = std::mem::take(&mut self.scope);
        let Rescan { gone, fresh } = self.nets.rescan(scope, &self.cells, world, conduits);
        let mut chains = Vec::new();
        for head in fresh {
            let ends = WorldEnds {
                factory,
                tanks: tanks_store,
                world,
            };
            if let Ok(chain) = scan(
                world,
                conduits.blocks(),
                conduits.tags(),
                &ends,
                &WithArrows(conduits.arrows()),
                head,
            ) {
                if super::super::intact::chain_loaded(world, &chain) {
                    chains.push((head, chain));
                }
            }
        }
        let mut found: Vec<Run> = Vec::new();
        for (head, chain) in chains {
            let source = open_end(factory, tanks_store, world, chain.source, true);
            let target = open_end(factory, tanks_store, world, chain.target, false);
            if let (Some((a, ta)), Some((b, tb))) = (source, target) {
                found.push(Run {
                    head,
                    chain,
                    ends: (a, b),
                    tanks: (ta, tb),
                });
            } else {
                self.nets.retry(head);
            }
        }
        let back = self.swap_runs(&gone, found, world, conduits, factory, tanks_store);
        self.resume_parked(world, conduits, factory, tanks_store);
        back
    }

    // 把作废分组的线换成新找到的线。一样的线或仅因区块卸载而未见矛盾的线留着，全都一样时线集不动。
    fn swap_runs(
        &mut self,
        gone: &BTreeSet<BlockPos>,
        found: Vec<Run>,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        tanks_store: &crate::site::tanks::Tanks,
    ) -> Vec<Dropped> {
        let mut dead = track::positions(gone, &self.runs, |r| r.head);
        let (mut kept, mut fresh) = (BTreeSet::new(), Vec::new());
        for run in found {
            if let Ok(i) = self.runs.binary_search_by_key(&run.head, |r| r.head) {
                if self.runs[i] == run {
                    kept.insert(i);
                    continue;
                }
            }
            let mut link = link_for(&run, tanks_store);
            let mut state = self
                .parked
                .remove(&Route::of(&run.chain))
                .unwrap_or_else(|| link.line.capture());
            state.now_ms = factory.plant.now_ms().saturating_sub(state.pending_ms);
            link.line.restore(state).expect("路径已匹配");
            fresh.push((run, link));
        }
        let is_end = |p| factory.machines.machine_at(p).is_some() || tanks_store.is_tank(world, p);
        for &i in &dead {
            if kept.contains(&i) {
                continue;
            }
            let run = &self.runs[i];
            if !end_alive(factory, tanks_store, run.ends.0, run.chain.source)
                || !end_alive(factory, tanks_store, run.ends.1, run.chain.target)
            {
                continue;
            }
            if let Some(missing) =
                super::super::intact::chain_intact(world, conduits, &run.chain, &is_end, &|_| false)
            {
                kept.insert(i);
                self.nets.keep(run.head, run.chain.cells.clone(), missing);
            }
        }
        dead.retain(|i| !kept.contains(i));
        let cells = &self.cells;
        let unseen = |p| track::unseen(cells, world, conduits, Family::FluidPipe, p);
        let mut back = std::mem::take(&mut self.cut);
        back.extend(transit::release(&mut self.parked, world, unseen));
        if dead.is_empty() && fresh.is_empty() {
            return back;
        }
        let mut set = self.links.write().unwrap_or_else(|e| e.into_inner());
        let (_, links) = set.replace(Vec::new(), Vec::new());
        let old = std::mem::take(&mut self.runs).into_iter().zip(links);
        let (lines, retired) = track::splice(old, &dead, fresh, |(r, _)| r.head);
        for (run, mut link) in retired {
            back.extend(give_back(factory, tanks_store, &run, &mut link));
        }
        let (runs, links) = lines.into_iter().unzip();
        self.runs = runs;
        set.replace(Vec::new(), links);
        back
    }

    // 读档停放的流体管在整条未载全、端点已驻留且未见矛盾时，按上次载全的线路先恢复流动。
    fn resume_parked(
        &mut self,
        world: &World,
        conduits: &Conduits,
        factory: &Factory,
        tanks_store: &mut crate::site::tanks::Tanks,
    ) {
        if self.parked.is_empty() {
            return;
        }
        let occupied: BTreeSet<BlockPos> = self
            .runs
            .iter()
            .flat_map(|r| r.chain.cells.iter().copied())
            .collect();
        let mut ready = Vec::new();
        for route in self.parked.keys() {
            let tag = conduits.tags().tag_at(route.first_cell());
            let chain = route.to_chain(Family::FluidPipe, tag);
            if chain.cells.iter().any(|c| occupied.contains(c)) {
                continue;
            }
            let Some(&head) = chain.cells.iter().min() else {
                continue;
            };
            let is_end =
                |p| factory.machines.machine_at(p).is_some() || tanks_store.is_tank(world, p);
            let Some(missing) =
                super::super::intact::chain_intact(world, conduits, &chain, &is_end, &|_| false)
            else {
                continue;
            };
            let Some((a, ta)) = open_parked_end(factory, tanks_store, world, chain.source, true)
            else {
                continue;
            };
            let Some((b, tb)) = open_parked_end(factory, tanks_store, world, chain.target, false)
            else {
                continue;
            };
            ready.push((route.clone(), head, chain, (a, b), (ta, tb), missing));
        }
        if ready.is_empty() {
            return;
        }
        let mut fresh = Vec::new();
        for (route, head, chain, ends, tanks, missing) in ready {
            let Some(mut state) = self.parked.remove(&route) else {
                continue;
            };
            let run = Run {
                head,
                chain,
                ends,
                tanks,
            };
            let mut link = link_for(&run, tanks_store);
            state.now_ms = factory.plant.now_ms().saturating_sub(state.pending_ms);
            link.line.restore(state).expect("路径已匹配");
            self.nets.keep(run.head, run.chain.cells.clone(), missing);
            fresh.push((run, link));
        }
        let mut set = self.links.write().unwrap_or_else(|e| e.into_inner());
        let (_, links) = set.replace(Vec::new(), Vec::new());
        let old = std::mem::take(&mut self.runs).into_iter().zip(links);
        let (lines, _) = track::splice(old, &[], fresh, |(r, _)| r.head);
        let (runs, links) = lines.into_iter().unzip();
        self.runs = runs;
        set.replace(Vec::new(), links);
    }
}

// 一条旧线拆掉时把液体退回源端，放不下的交给调用方。
fn give_back(
    factory: &Factory,
    tanks_store: &crate::site::tanks::Tanks,
    run: &Run,
    link: &mut FluidLink,
) -> Option<Dropped> {
    let (fluid, ml) = link.line.drain()?;
    // 源储罐已经拆掉：它的存储没人认领了，液体不能退进去，要交给调用方。
    let alive = match run.ends.0 {
        End::Tank(pos, id) => tanks_store
            .all()
            .get(&pos)
            .is_some_and(|t| Arc::as_ptr(t) as *const () as usize == id),
        End::Machine(id) => factory.machines.machine_at(run.chain.source) == Some(id),
    };
    let taken = if alive && link.line.source_open() {
        link.src
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .fill(fluid, ml)
            .unwrap_or(0)
    } else {
        0
    };
    (taken < ml).then(|| Dropped {
        pos: run.chain.source,
        items: Vec::new(),
        fluids: vec![(fluid, ml - taken)],
    })
}
