//! 独立服务端的网页控制台接线：网关线程、地图列发布和迷雾存档域。
//!
//! 权威线程每刻调用 [`Feed::tick`]：限量把已加载区块的地表列写进共享存储，并把在线玩家
//! 周围的区块记进所属队伍的迷雾。网关线程只读这份存储，不碰世界，也不会让世界生成区块。
//! 数据都放在存档目录的 `web/` 下：`gateway/`（设备令牌与指令回执）、`columns.bin`、`fog.bin`。

mod blocks;
mod cameras;
mod claims;
mod commands;
mod commands_map;
mod fog;
mod marks;
mod provider;
mod receipt;
mod shared;
mod snapshot;

pub(crate) use cameras::actor;
pub use claims::{ClaimArea, ClaimStore, ClaimView};
pub use commands::{Action, Job, WebOps};
pub use fog::FogStore;
pub use marks::{Mark, MarkStore};
pub use receipt::WebReceipt;
pub use shared::{Shared, WebSetup};
pub use snapshot::{SnapshotJob, Snapshots};

use blocks::{Loaded, NamedRegistry};
use mw_session::PlayerId;
use mw_world::{Chunk, ChunkPos};
use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

const TICK_EVERY: Duration = Duration::from_millis(100);
const RESCAN_EVERY: Duration = Duration::from_secs(2);
/// 每次最多发布的区块列数，避免一刻里读太多方块。
const PER_TICK: usize = 6;
/// 玩家周围多少个区块半径内算到过。
const SEE_RADIUS: i32 = 4;

/// 权威线程一侧：持有共享数据和发布进度。
pub struct Feed {
    marks_rev: Option<u64>,
    claims_rev: Option<u64>,
    shared: Arc<Shared>,
    registry: NamedRegistry,
    todo: Vec<(i32, i32, i32)>,
    last_tick: Instant,
    last_scan: Option<Instant>,
}

impl Feed {
    /// `names` 是存档方块表；`reference` 按名称给出实心与液体属性，没有的名称按实心处理。
    pub fn new(
        shared: Arc<Shared>,
        names: &[String],
        reference: Option<&dyn mw_world::BlockRegistry>,
    ) -> Self {
        Self {
            marks_rev: None,
            claims_rev: None,
            shared,
            registry: NamedRegistry::new(names, reference),
            todo: Vec::new(),
            last_tick: Instant::now()
                .checked_sub(TICK_EVERY)
                .unwrap_or_else(Instant::now),
            last_scan: None,
        }
    }

    /// 共享数据，给发配对码和存盘用。
    pub fn shared(&self) -> &Arc<Shared> {
        &self.shared
    }

    /// 路标版本 `rev` 变了才调 `read`，发布一份新的副本。
    pub fn marks(&mut self, rev: u64, read: impl FnOnce() -> BTreeMap<u64, Vec<Mark>>) {
        if self.marks_rev != Some(rev) {
            self.marks_rev = Some(rev);
            self.shared.set_marks(read());
        }
    }

    /// 领地版本 `rev` 变了才调 `read`，发布一份新的副本。
    pub fn claims(&mut self, rev: u64, read: impl FnOnce() -> ClaimView) {
        if self.claims_rev != Some(rev) {
            self.claims_rev = Some(rev);
            self.shared.set_claims(read());
        }
    }

    /// 每刻调用，自己限速：约每 100 毫秒发布几列，每 2 秒重新列一遍已加载区块。
    pub fn tick(&mut self, chunks: &BTreeMap<ChunkPos, Chunk>, players: &[(PlayerId, [f32; 3])]) {
        if self.last_tick.elapsed() < TICK_EVERY {
            return;
        }
        self.last_tick = Instant::now();
        self.explore(players);
        if self.last_scan.is_none_or(|t| t.elapsed() >= RESCAN_EVERY) && self.todo.is_empty() {
            self.last_scan = Some(Instant::now());
            let mut top: BTreeMap<(i32, i32), i32> = BTreeMap::new();
            for p in chunks.keys() {
                let y = top.entry((p.x, p.z)).or_insert(p.y);
                *y = (*y).max(p.y);
            }
            self.todo = top
                .into_iter()
                .map(|((x, z), y)| (x, z, y * 16 + 8))
                .collect();
        }
        let src = Loaded {
            chunks,
            registry: &self.registry,
        };
        for _ in 0..PER_TICK {
            let Some((cx, cz, near_y)) = self.todo.pop() else {
                break;
            };
            self.shared.publish(&src, cx, cz, near_y);
        }
        self.shared.save_if_due();
    }

    fn explore(&self, players: &[(PlayerId, [f32; 3])]) {
        for (id, feet) in players {
            let (px, pz) = ((feet[0].floor() as i32) >> 4, (feet[2].floor() as i32) >> 4);
            for dz in -SEE_RADIUS..=SEE_RADIUS {
                for dx in -SEE_RADIUS..=SEE_RADIUS {
                    self.shared.explore(id.0, px + dx, pz + dz);
                }
            }
        }
    }
}

impl Drop for Feed {
    fn drop(&mut self) {
        self.shared.save();
    }
}

#[cfg(test)]
mod tests;
