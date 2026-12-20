//! 服务端的物理宿主：流体、下落与支撑由 `mw-mod-physics` 独占，本文件只做接线。
//!
//! - 时间：模拟线程每个固定步长把世界毫秒时钟交给 [`PhysicsState::advance`]，
//!   流体每 50 ms、下落与支撑每 60 ms 一步，补算与预算上限见域包，结果与调度频率无关。
//! - 写格子：拟议的格子变化经地形系统的 `place` 命令一次提交（要么全成要么全不成），
//!   提交后逐区块调用 `mark_chunk_dirty`，区块修订与发布、落盘与玩家编辑走同一条路径。
//! - 观察：玩家与管理命令改了区块（区块修订变了）时，该区块及六个相邻区块按格重新排队，
//!   覆盖跨区块边缘的邻格影响；物理自己写的区块修订被记下，不会自己触发自己。
//!   新装载的区块按单机的区块载入规则排队，卸载的区块丢弃其中的待查项。
//! - 存档：状态域 `base_physics`（存储域名不许冒号，载荷即 `base:physics` v1，与单机同名同字节），
//!   没有该域或读不出时按旧档方式从已装载区块重建，队列只是可重建的派生数据。
//! - 与单机不同：碎掉的方块不产生掉落物，也不处理木门另一半，掉落与门由地形与掉落域的负责方接入。

use super::physics_view::{Cells, PhysicsBlocks};
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_mod_physics::{decode_v1, encode_v1, PhysicsState, Pos};
use mw_runtime::{RawCmd, StateStore};
use mw_world::{ChunkPos, CHUNK_SIZE};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 物理状态的存储域名，与单机宿主一致。
pub(super) const PHYSICS_DOMAIN: &str = "base_physics";
/// 物理提交地形命令用的写者编号，不与任何玩家或管理命令（零号写者）的操作号相撞。
const WRITER: u64 = u64::MAX;

pub(super) struct PhysicsHost {
    state: PhysicsState,
    /// 没有物理存档：新装载的区块按坐标并入全部待查项。
    legacy: bool,
    blocks: Option<Arc<PhysicsBlocks>>,
    seen: BTreeSet<ChunkPos>,
    revs: BTreeMap<[i32; 3], u64>,
    last_op: u64,
}

fn at(c: ChunkPos) -> Pos {
    [c.x, c.y, c.z]
}

impl PhysicsHost {
    pub(super) fn open(store: &mut dyn StateStore, now_ms: u64) -> Result<Self> {
        let mut host = Self {
            state: PhysicsState::at(now_ms),
            legacy: true,
            blocks: None,
            seen: BTreeSet::new(),
            revs: BTreeMap::new(),
            last_op: 0,
        };
        if let Some(bytes) = store.read_state(PHYSICS_DOMAIN)? {
            match decode_v1(&bytes) {
                Ok(mut state) => {
                    state.skip_to(now_ms);
                    host.state = state;
                    host.legacy = false;
                }
                Err(e) => eprintln!("存档里的物理状态读不出：{e}，按旧档方式从已载入区块重建"),
            }
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        store.write_state(PHYSICS_DOMAIN, &encode_v1(&self.state))?;
        Ok(())
    }

    /// 吸收自上次以来的区块装卸与外部改动。
    fn observe(&mut self, view: &Cells, revs: &BTreeMap<[i32; 3], u64>) {
        let now: BTreeSet<ChunkPos> = view.terrain.chunks.keys().copied().collect();
        let gone: Vec<Pos> = self.seen.difference(&now).map(|&c| at(c)).collect();
        self.state.forget_chunks(&gone);
        for &c in now.difference(&self.seen) {
            if self.legacy {
                self.state.adopt_chunks(view, &[at(c)]);
            } else {
                self.state.notify_chunk(view, at(c));
            }
        }
        let mut touched = BTreeSet::new();
        for (k, rev) in revs {
            let pos = ChunkPos::new(k[0], k[1], k[2]);
            if self.revs.get(k) == Some(rev) || !self.seen.contains(&pos) {
                continue;
            }
            touched.insert(pos);
            for d in [
                [1, 0, 0],
                [-1, 0, 0],
                [0, 1, 0],
                [0, -1, 0],
                [0, 0, 1],
                [0, 0, -1],
            ] {
                touched.insert(ChunkPos::new(pos.x + d[0], pos.y + d[1], pos.z + d[2]));
            }
        }
        let touched: Vec<Pos> = touched
            .into_iter()
            .filter(|c| now.contains(c))
            .map(at)
            .collect();
        self.state.adopt_chunks(view, &touched);
        self.revs.clone_from(revs);
        self.seen = now;
    }
}

impl AuthorityState {
    /// 把物理推进到世界时钟，拟议的格子变化经地形命令提交。
    pub(in crate::authority) fn step_physics(&mut self) -> Result<()> {
        let now = self.world.now_ms();
        if self.wildlife.physics.blocks.is_none() {
            self.wildlife.physics.blocks = Some(Arc::new(PhysicsBlocks::build(&self.block_names)?));
        }
        let blocks = self
            .wildlife
            .physics
            .blocks
            .clone()
            .context("physics blocks")?;
        let host = &mut self.wildlife.physics;
        let proposed = {
            let (_, terrain) = self
                .world
                .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
                .context("missing terrain snapshot")?;
            let view = Cells {
                terrain,
                blocks: &blocks,
            };
            host.observe(&view, &self.chunk_revs);
            host.state.advance(&view, now)
        };
        if proposed.sets.is_empty() {
            return Ok(());
        }
        let lines = proposed
            .sets
            .iter()
            .map(|(p, b)| {
                let name = self
                    .block_names
                    .get(b.0 as usize)
                    .context("physics block")?;
                Ok(format!("place {} {} {} {name}", p[0], p[1], p[2]))
            })
            .collect::<Result<Vec<_>>>()?;
        let op = now.max(host.last_op + 1);
        let expected_revision = self.world.revision(TERRAIN_ID).unwrap_or(0);
        // 与单机一致：地形拒绝写入（区块恰在此刻被淘汰）时丢弃这一批，队列由后续区块事件重建。
        if let Err(e) = self.world.submit(RawCmd {
            target: TERRAIN_ID.into(),
            player: WRITER,
            op,
            expected_revision,
            payload: lines.join("\n").into_bytes(),
        }) {
            eprintln!("physics write rejected: {e:?}");
            return Ok(());
        }
        self.wildlife.physics.last_op = op;
        let touched: BTreeSet<ChunkPos> = proposed
            .sets
            .iter()
            .map(|(p, _)| {
                let [x, y, z] = p.map(|v| v.div_euclid(CHUNK_SIZE));
                ChunkPos::new(x, y, z)
            })
            .collect();
        for pos in touched {
            self.mark_chunk_dirty(pos);
            let key = [pos.x, pos.y, pos.z];
            let rev = self.chunk_revs.get(&key).copied().unwrap_or(0);
            self.wildlife.physics.revs.insert(key, rev);
        }
        Ok(())
    }
}
