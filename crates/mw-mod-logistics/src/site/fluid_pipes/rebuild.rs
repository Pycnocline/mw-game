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
                chains.push((head, chain));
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
        self.swap_runs(&gone, found, world, factory, tanks_store)
    }

    // 把作废分组的线换成新找到的线。一样的线留着，全都一样时线集不动。
    fn swap_runs(
        &mut self,
        gone: &BTreeSet<BlockPos>,
        found: Vec<Run>,
        world: &World,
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
        dead.retain(|i| !kept.contains(i));
        let mut back = transit::release(&mut self.parked, world);
        if dead.is_empty() && fresh.is_empty() {
            return back;
        }
        let mut set = self.links.write().unwrap_or_else(|e| e.into_inner());
        let (_, links) = set.replace(Vec::new(), Vec::new());
        let old = std::mem::take(&mut self.runs).into_iter().zip(links);
        let (lines, retired) = track::splice(old, &dead, fresh, |(r, _)| r.head);
        for (run, mut link) in retired {
            back.extend(give_back(tanks_store, &run, &mut link));
        }
        let (runs, links) = lines.into_iter().unzip();
        self.runs = runs;
        set.replace(Vec::new(), links);
        back
    }
}

// 一条旧线拆掉时把液体退回源端，放不下的交给调用方。
fn give_back(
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
        End::Machine(_) => true,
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
