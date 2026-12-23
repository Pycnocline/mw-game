//! 载具上的设备、管线和箱子怎么报给工厂。
//!
//! 坐标都是口袋坐标。方块先写进镜像的附页（`World::set_annex`），再当作方块变化交给工厂，
//! 管线和漏斗因此能看见邻格。附页不算地形，辆数再多也不影响地形同步。

use super::{chest_source::ServerChests, FactoryHost};
use mw_fleet::{pocketed, SpaceKey};
use mw_mod_containers::Containers as Server;
use mw_world::{BlockId, BlockPos, WorldEvent, AIR};
use std::collections::BTreeSet;

impl FactoryHost {
    /// 载具上的方块变化。`gone` 是一格都不剩的那几辆，它们的附页一起撕掉；
    /// `looped` 是大环，接缝两边隔得远，不写附页。返回是否改过服务端箱子。
    pub(in crate::authority) fn aboard_changed(
        &mut self,
        events: &[WorldEvent],
        (gone, looped): (&BTreeSet<SpaceKey>, &BTreeSet<SpaceKey>),
        server: &mut Server,
    ) -> bool {
        self.annex(events, |key| !looped.contains(&key));
        let report = |host: &mut Self| {
            let state = &mut host.state;
            state.aboard_changed(&host.mirror, events, &mut host.containers)
        };
        let (left, touched) = self.lend_chests(server, report);
        self.queue_returns(&left);
        if !gone.is_empty() {
            let ours = |at| pocketed(at).is_some_and(|(key, _)| gone.contains(&key));
            self.mirror.drop_annex(|c| ours(c.origin()));
        }
        touched
    }

    /// 载具上的一台设备或一格管子没了：内容全倒出来，没有就是空的。`block` 是工厂认得的那种方块。
    /// 管线断开时货先退回还在的箱子，另外返回是否因此改过服务端箱子。
    pub(in crate::authority) fn discard_aboard(
        &mut self,
        pos: BlockPos,
        block: Option<BlockId>,
        server: &mut Server,
    ) -> (Vec<(u32, u32)>, bool) {
        let (mut out, mut touched) = (Vec::new(), false);
        if let Some(old) = block {
            let gone = [WorldEvent::BlockChanged { pos, old, new: AIR }];
            // 没写过附页的（大环上的）不用擦。
            let written = self.mirror.chunk(pos.chunk()).is_some();
            self.annex(&gone, |_| written);
            let report = |host: &mut Self| {
                let state = &mut host.state;
                state.aboard_changed(&host.mirror, &gone, &mut host.containers)
            };
            let (live, changed) = self.lend_chests(server, report);
            out.extend(live.into_iter().flat_map(|d| d.items));
            touched = changed;
        }
        let parked = self.state.discard(pos);
        out.extend(parked.into_iter().flat_map(|d| d.items));
        (out, touched)
    }

    /// 取走载具上没处放的货物。
    pub(in crate::authority) fn take_adrift(&mut self) -> Vec<(BlockPos, u32, u32)> {
        std::mem::take(&mut self.adrift)
    }

    /// 改线时借用服务端的箱子：先换成服务端的内容，`work` 里退回箱子的货随后写回，
    /// 新接上的箱子再补上内容。返回 `work` 的结果和是否改过服务端箱子。
    ///
    /// 服务端已经没有的箱子先清空，免得工厂这边再掉一遍。
    pub(super) fn lend_chests<T>(
        &mut self,
        server: &mut Server,
        work: impl FnOnce(&mut Self) -> T,
    ) -> (T, bool) {
        self.sync_chests
            .note_source(server.changed_since(&mut self.chests_seen));
        self.sync_chests
            .clear_removed(&self.containers, &ServerChests(server));
        self.sync_chests
            .refresh(&self.containers, &ServerChests(server));
        let out = work(self);
        let back = self
            .sync_chests
            .write_back(&self.containers, &mut ServerChests(server));
        for (pos, item, count) in back.overflow {
            self.queue_return(pos, item, count);
        }
        self.sync_chests
            .refresh(&self.containers, &ServerChests(server));
        (out, back.touched)
    }

    fn annex(&mut self, events: &[WorldEvent], writes: impl Fn(SpaceKey) -> bool) {
        for event in events {
            if let WorldEvent::BlockChanged { pos, new, .. } = *event {
                if pocketed(pos).is_some_and(|(key, _)| writes(key)) {
                    self.mirror.set_annex(pos, new);
                }
            }
        }
    }
}
