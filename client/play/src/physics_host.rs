//! 单机的物理宿主：流体、下落与支撑由 `mw-mod-physics` 独占，本文件只做接线。
//!
//! - 时间：钩子拿到的整数游戏毫秒区间直接交给 [`PhysicsState::advance`]（流体每 50 ms 一步，
//!   下落与支撑每 60 ms 一步，一次调度含补算至多 4 和 3 步，见 `simulation-hosts.md` 第 5 节），
//!   不再有 `f32` 累加器，帧率与卡顿不改变追到同一游戏时刻的结果。
//! - 写格子：拟议的格子变化 [`Proposed::sets`] 经地形域 [`mw_mod_terrain::commit`] 写进区块世界，
//!   碎掉的方块 [`Proposed::broke`] 走原有的掉落路径。
//! - 事件：玩家与别处的方块变化经 `notify_changed_many` 成批入队；物理自己写的格子在推进里已入队，
//!   下一帧回流的同一事件要跳过，否则按到达帧补一次会让队列随帧率不同。
//! - 存档：状态域 [`PHYSICS_DOMAIN`] 每个维度各存一份，与区块同一代提交。没有该域但有
//!   `runtime_local` 的是旧档，首个会话里每载入一个区块就按坐标并入一次（`adopt_chunks`）。
//! - 维度停放期间不推进；恢复活动时 [`PhysicsState::skip_to`] 跳过停放的那段，与此前一致。
//! - 载入存档时放弃欠下的步数（[`PhysicsState::drop_backlog`]），队列保留。

mod blast;
mod drops;

use crate::actions::WorldWriter;
use crate::dropped::Dropped;
use crate::production::Frame;
use crate::saving::Saving;
use blast::{Blast, BLAST_DOMAIN};
use mw_mod_physics::{decode_v1, encode_v1, FallMode, PhysicsRead, PhysicsState, Pos};
use mw_mod_terrain::{TerrainStage, TerrainState};
use mw_runtime::local::Interval;
use mw_runtime::StateStore;
use mw_world::{
    BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, LocalPos, Registry, World, WorldEvent,
};
use std::collections::{BTreeMap, BTreeSet};

/// 单机存档里物理状态的域名。存储域名只许小写字母、数字、`_` 与 `-`，
/// 所以联机系统标识 `base:physics` 的冒号在这里写成下划线；载荷是同一份 v1 编码。
pub(crate) const PHYSICS_DOMAIN: &str = "base_physics";

/// 一个维度实例的物理状态。
pub(crate) struct Physics {
    state: PhysicsState,
    /// 旧档首个会话：载入的区块按坐标并入待查队列。
    legacy: bool,
    /// 这一帧由物理和爆炸写下的格子，下一帧回流的同一事件已经入过队，不再重复通知。
    own: BTreeSet<(Pos, BlockId)>,
    /// 本帧待移交给车队物理的悬空重力方块连通簇。
    loose: Vec<Vec<(Pos, BlockId)>>,
    /// 引信与冲击波，和下落、流体同一个时钟。
    pub(crate) blast: Blast,
}

/// 一次推进改动超过这么多格时按区块成批写。
const BULK_FROM: usize = 256;

fn write_bulk(world: &mut World, reg: &Registry, sets: &[(Pos, BlockId)]) {
    let mut edits: BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>> = BTreeMap::new();
    for &(p, b) in sets {
        let at = BlockPos::new(p[0], p[1], p[2]);
        edits.entry(at.chunk()).or_default().push((at.local(), b));
    }
    for (chunk, cells) in edits {
        world.edit_chunk(chunk, &cells, reg);
    }
}

struct Cells<'a> {
    world: &'a World,
    reg: &'a Registry,
}

impl PhysicsRead for Cells<'_> {
    fn block(&self, pos: Pos) -> Option<BlockId> {
        self.world.block(BlockPos::new(pos[0], pos[1], pos[2]))
    }
    fn registry(&self) -> &dyn BlockRegistry {
        self.reg
    }
    fn chunk_blocks(&self, chunk: Pos) -> Option<Vec<BlockId>> {
        let pos = mw_world::ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        self.world.chunk(pos).map(|c| c.palette().to_vec())
    }
    fn each_block(&self, chunk: Pos, f: &mut dyn FnMut(usize, BlockId)) {
        let pos = mw_world::ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        for (at, block) in self.world.chunk(pos).into_iter().flat_map(|c| c.iter()) {
            f(at.index(), block);
        }
    }
}

fn chunk_of(c: mw_world::ChunkPos) -> Pos {
    [c.x, c.y, c.z]
}

impl Physics {
    /// 空状态，时钟从 `now_ms` 起：新世界和没有存档目录的会话。
    pub(crate) fn fresh(now_ms: u64) -> Self {
        Self {
            state: PhysicsState::at(now_ms),
            legacy: false,
            own: BTreeSet::new(),
            loose: Vec::new(),
            blast: Blast::fresh(now_ms),
        }
    }

    /// 读本维度的物理状态；没有存档、域缺失或读不出时的处理见模块说明。
    pub(crate) fn open(saving: Option<&Saving>, now_ms: u64) -> Self {
        let Some(s) = saving else {
            return Self::fresh(now_ms);
        };
        let read = s.with_store(|st| -> Result<_, String> {
            let own = st.read_state(PHYSICS_DOMAIN).map_err(|e| e.to_string())?;
            let seen = st.read_state("runtime_local").map_err(|e| e.to_string())?;
            let blast = st.read_state(BLAST_DOMAIN).map_err(|e| e.to_string())?;
            Ok((own, seen.is_some(), blast))
        });
        let (read, blast) = match read {
            Ok((own, seen, blast)) => (Ok((own, seen)), blast),
            Err(e) => (Err(e), None),
        };
        let mut physics = match read {
            Ok((Some(bytes), _)) => match decode_v1(&bytes) {
                Ok(mut state) => {
                    state.skip_to(now_ms);
                    state.drop_backlog();
                    Self {
                        state,
                        ..Self::fresh(now_ms)
                    }
                }
                Err(e) => Self::rebuilt(now_ms, &format!("存档里的物理状态读不出：{e}")),
            },
            Ok((None, true)) => Self::legacy(now_ms),
            Ok((None, false)) => Self::fresh(now_ms),
            Err(e) => Self::rebuilt(now_ms, &format!("存档里的物理状态读不出：{e}")),
        };
        physics.blast = Blast::open(blast, now_ms);
        physics
    }

    fn legacy(now_ms: u64) -> Self {
        Self {
            legacy: true,
            ..Self::fresh(now_ms)
        }
    }

    /// 队列只是可重建的派生数据：读不出时按旧档重建，不拒绝开档。
    fn rebuilt(now_ms: u64, why: &str) -> Self {
        eprintln!("{why}，按旧档方式从已载入区块重建");
        Self::legacy(now_ms)
    }

    pub(crate) fn save(&self, store: &mut dyn StateStore) -> Result<(), String> {
        store
            .write_state(PHYSICS_DOMAIN, &encode_v1(&self.state))
            .map_err(|e| e.to_string())?;
        self.blast.save(store)
    }

    pub(crate) fn state(&self) -> &PhysicsState {
        &self.state
    }

    pub(crate) fn set_fall_mode(&mut self, mode: FallMode) {
        self.state.set_fall_mode(mode);
    }

    pub(crate) fn fall_in_grid(&mut self, positions: &[Pos]) {
        self.state.fall_in_grid(positions);
    }

    pub(crate) fn take_loose(&mut self) -> Vec<Vec<(Pos, BlockId)>> {
        std::mem::take(&mut self.loose)
    }

    /// 吸收这一帧的世界事件。
    fn observe(&mut self, world: &World, reg: &Registry, events: &[WorldEvent]) {
        let view = Cells { world, reg };
        let own = std::mem::take(&mut self.own);
        // 相邻的方块变化攒成一批，遇到区块装卸先交出去，次序不变。
        let mut changed = Vec::new();
        for e in events {
            if let WorldEvent::BlockChanged { pos, new, .. } = *e {
                let at = [pos.x, pos.y, pos.z];
                if !own.contains(&(at, new)) {
                    changed.push(at);
                }
                continue;
            }
            self.state.notify_changed_many(&view, &changed);
            changed.clear();
            match *e {
                WorldEvent::ChunkLoaded(c) if self.legacy => {
                    self.state.adopt_chunks(&view, &[chunk_of(c)]);
                }
                WorldEvent::ChunkLoaded(c) => self.state.notify_chunk(&view, chunk_of(c)),
                WorldEvent::ChunkUnloaded(c) => self.state.forget_chunks(&[chunk_of(c)]),
                WorldEvent::BlockChanged { .. } => {}
            }
        }
        self.state.notify_changed_many(&view, &changed);
    }
}

impl Frame<'_> {
    /// 吸收这一帧的世界事件，再把物理和爆炸推进到 `time.to`，见 [`Frame::nature`]。
    pub(crate) fn physics(
        &mut self,
        terrain: &mut TerrainState,
        items: &mw_items::ItemRegistry,
        events: &[WorldEvent],
        time: Interval,
    ) -> (Vec<Dropped>, bool) {
        let ph = &mut *self.physics;
        ph.observe(self.streamer.world(), self.registry, events);
        ph.state.skip_to(time.from);
        // 整机缺了一角就整台倒下；蓝图和命令放下的主格在这里补上占位格。
        let fallen = mw_world::body::mend(self.streamer.world_mut(), self.registry, events);
        crate::beds::mend(self.streamer.world_mut(), self.registry, events);
        let mut drops = self.drop_broken(items, fallen);
        let (more, blasted) = self.nature(terrain, items, time);
        drops.extend(more);
        (drops, blasted)
    }

    /// 把物理推进到 `to`，返回碎掉的方块与枯萎树叶变成的物品。
    fn physics_to(
        &mut self,
        terrain: &mut TerrainState,
        items: &mw_items::ItemRegistry,
        to: u64,
    ) -> Vec<Dropped> {
        let ph = &mut *self.physics;
        let view = Cells {
            world: self.streamer.world(),
            reg: self.registry,
        };
        let active_chunks = self
            .sim_range
            .map(|range| range.active_pos_set(self.streamer.world().loaded()));
        let proposed = ph.state.advance_in(&view, to, active_chunks.as_ref());
        ph.loose.extend(proposed.loose);
        let mut stage = TerrainStage::default();
        for &(p, b) in &proposed.sets {
            stage.set(p, b);
            ph.own.insert((p, b));
        }
        let world = self.streamer.world_mut();
        let mut writer = WorldWriter {
            world,
            reg: self.registry,
            refused: 0,
        };
        if proposed.sets.len() > BULK_FROM {
            // 灌水这类成片改动按区块整批写，光照与网格各区块只重建一次。
            write_bulk(writer.world, self.registry, &proposed.sets);
        } else {
            mw_mod_terrain::commit(&mut writer, terrain, &stage, to);
            // 物理写的格子不进动作的“本条请求改写”清单。
            terrain.take_changes();
        }
        let broke = proposed.broke.into_iter();
        let mut drops = self.drop_broken(
            items,
            broke.map(|(p, block)| (BlockPos::new(p[0], p[1], p[2]), block)),
        );
        drops.extend(
            self.drop_decayed(
                items,
                proposed
                    .decayed
                    .into_iter()
                    .map(|(p, block)| (BlockPos::new(p[0], p[1], p[2]), block)),
            ),
        );
        drops
    }
}
