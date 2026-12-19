//! 按区域并行结算到期站点，结果与串行一致。

use super::{Entry, Site, SiteChanged, Sites};
use crate::{BlockPos, Context, RegionGrid, RegionId};
use std::collections::BTreeMap;
use std::sync::Arc;

type Done<V> = (u64, BlockPos, Arc<V>);
type Work<S> = (BlockPos, Entry<S>, Vec<Done<<S as Site>::View>>);

impl<S: Site> Sites<S> {
    pub(super) fn tick_sharded(&mut self, ctx: &mut Context<'_>, grid: RegionGrid, now: u64) {
        let seed = self.seed;
        let resumed = self.resumed;
        let mut groups: BTreeMap<RegionId, Vec<Work<S>>> = BTreeMap::new();
        while let Some(&(t, p)) = self.queue.first() {
            if t > now {
                break;
            }
            self.queue.pop_first();
            let row = self.cells.remove(&p).expect("队列只包含已安装的站点");
            groups
                .entry(grid.of_block(p))
                .or_default()
                .push((p, row, Vec::new()));
        }
        let mut groups: Vec<Vec<Work<S>>> = groups.into_values().collect();
        ctx.par().each(&mut groups, |group| {
            for (p, row, done) in group.iter_mut() {
                // 恢复后逾期的预约只按当前时刻结算一次。
                if resumed && row.due.is_some_and(|t| t < now) {
                    if row.state.advance(row.at, now, seed) {
                        done.push((now, *p, Arc::new(row.state.view())));
                    }
                    row.schedule(now);
                }
                while let Some(t) = row.due.filter(|&t| t <= now) {
                    if row.state.advance(row.at, t, seed) {
                        done.push((t, *p, Arc::new(row.state.view())));
                    }
                    row.schedule(t);
                }
            }
        });
        let mut done = Vec::new();
        for (p, row, d) in groups.into_iter().flatten() {
            if let Some(next) = row.due {
                self.queue.insert((next, p));
            }
            done.extend(d);
            self.cells.insert(p, row);
        }
        done.sort_by_key(|(t, p, _)| (*t, *p));
        if !done.is_empty() {
            ctx.changed();
        }
        for (at_ms, pos, view) in done {
            self.views.insert(pos, view);
            ctx.emit(SiteChanged {
                system: S::ID,
                pos,
                at_ms,
            });
        }
    }
}
