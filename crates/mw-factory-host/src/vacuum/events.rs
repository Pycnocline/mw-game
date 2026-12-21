//! 区块流入只查带吸物箱的调色板。卸载保留名单，原位拆换重新计时。

use super::{block, VacuumSite};
use mw_world::{BlockPos, World, WorldEvent};

fn cell(p: BlockPos) -> [i32; 3] {
    [p.x, p.y, p.z]
}

impl VacuumSite {
    /// 与宿主的容器生命周期同步。方块表没有该型号时不扫描区块。
    pub fn on_events(&mut self, world: &World, events: &[WorldEvent], now_ms: u64) {
        self.track(world, events, now_ms, |_| {});
    }

    pub(crate) fn track(
        &mut self,
        world: &World,
        events: &[WorldEvent],
        now_ms: u64,
        mut found: impl FnMut(BlockPos),
    ) {
        let Some(kind) = self.kind else { return };
        for event in events {
            match *event {
                WorldEvent::BlockChanged { pos, old, new } => {
                    if new == kind {
                        self.place(cell(pos), now_ms);
                        found(pos);
                    } else if old == kind {
                        self.remove(cell(pos));
                    }
                }
                WorldEvent::ChunkLoaded(c) => {
                    let Some(chunk) = world.chunk(c) else {
                        continue;
                    };
                    // 存档中的表只负责拍期和名单，地形决定该位置还是不是吸物箱。
                    if let Some(entries) = self.chunks.get(&c) {
                        let stale: Vec<_> = entries
                            .iter()
                            .filter(|v| chunk.get(block(v.pos).local()) != kind)
                            .map(|v| v.pos)
                            .collect();
                        for p in stale {
                            self.remove(p);
                        }
                    }
                    if !chunk.palette().contains(&kind) {
                        continue;
                    }
                    let origin = c.origin();
                    for (at, id) in chunk.iter() {
                        if id == kind {
                            let pos = origin.offset([at.x.into(), at.y.into(), at.z.into()]);
                            self.place(cell(pos), now_ms);
                            found(pos);
                        }
                    }
                }
                WorldEvent::ChunkUnloaded(_) => {}
            }
        }
    }
}
