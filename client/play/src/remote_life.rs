//! 远端只读投影。生物、掉落分别用独立编号空间，表现插值不改权威位姿。
use crate::remote::parked;
pub use crate::remote_deaths::RemoteActor;
use crate::remote_drops::{replace_chunk_drops, RemoteDropEntry};
use crate::VoxelGame;
use mw_mod_drops::ItemDrop;
use mw_runtime::{ActorPose, ActorRecord};
use mw_scene::voxel::actors::{interpolate_actors, ActorMotion, ActorRenderInstance};
use mw_world::{environment::Environment, BlockId, BlockPos, Chunk, ChunkPos, CHUNK_SIZE};
use std::collections::BTreeMap;
/// 与地形同版的掉落物。携带外层坐标（归属区块）、局部坐标（随舱显示）、空间标识与采样时刻。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RemoteDrop {
    /// 掉落编号。
    pub id: u64,
    /// 外层世界毫米坐标（决定归属区块）。
    pub pos_mm: [i32; 3],
    /// 所属参考系内的局部毫米坐标（普通世界等于 `pos_mm`）。
    pub local_pos_mm: [i32; 3],
    /// 所属维度标识（例如 `"base:overworld"`）。
    pub dim: String,
    /// 所属附着空间编号（`None` 为普通世界）。
    pub space_id: Option<u32>,
    /// 所属参考系标识（例如 `"base:world"` 或 `"space:7"`）。
    pub frame: String,
    /// 权威采样时刻（游戏毫秒）。
    pub time_ms: u64,
    /// 单调递增发布版本号。
    pub version: u64,
    /// 物品键。
    pub item: String,
    /// 数量。
    pub count: u32,
}

/// 服务端发来的生物、掉落和窗口内容。
#[derive(Default)]
pub(crate) struct RemoteLife {
    pub(crate) records: BTreeMap<u64, ActorRecord>,
    motions: Vec<ActorMotion>,
    /// 工程单位，只画不参与碰撞和点选。
    pub(crate) crew: crate::remote::crew::Units,
    /// 各远端生物最近见到的受伤序号，用于检测新伤害并与本地近战预测去重。
    hurt_seqs: BTreeMap<u64, u16>,
    /// 近期击杀去重与离场位姿短暂缓存（仅收到 `MWE1/D` 后才播放动画）。
    pub(crate) deaths: crate::remote_deaths::RemoteDeaths,
    pub(crate) drops: BTreeMap<u64, (ChunkPos, u64, ItemDrop)>,
    /// 扩展元数据表（空间、参考系、局部坐标与采样时刻），与 `drops` 同键同生命周期。
    pub(crate) drop_meta: BTreeMap<u64, RemoteDropEntry>,
    /// 已见到或已移除的掉落物最高版本，防止乱序旧区块帧复活已移除物品。
    pub(crate) drop_high_water: BTreeMap<u64, u64>,
    /// 只保留最后一扇窗口的权威副本，撤权或换维时清空。
    pub(crate) chest: Option<(BlockPos, BlockId, crate::chests::SharedChest)>,
    /// 准星指着的东西向服务端问到了哪一步。
    pub(crate) looked: crate::look_remote::Looked,
    /// 全局发布号，合并同一轮场景差量和在线列表带来的吸物箱通知。
    vacuum_revision: u64,
    scenes: BTreeMap<ChunkPos, u64>,
    /// 各区块下发的大型设备景象。
    pub(crate) spectacles: BTreeMap<ChunkPos, Vec<mw_world::spectacle::Spectacle>>,
    revision: u64,
    serial: u64,
    alpha: f32,
    /// 位置被服务端改过以后，镜头还差多少没跟上。
    pub(crate) slip: crate::remote::redo::Slip,
    /// 服务端最近回来的管里在途货、机器进出面和搬运车。
    #[cfg(feature = "factory")]
    pub(crate) marks: mw_factory_host::WorkshopMarks,
    /// 认控制器方块用的蓝图表，第一次空手右键时建。
    #[cfg(feature = "factory")]
    pub(crate) controllers: Option<Option<mw_mod_structure::StructureSite>>,
    /// 这份在途货收到的时刻，插值用。
    #[cfg(feature = "factory")]
    pub(crate) marks_at: Option<std::time::Instant>,
}
impl RemoteLife {
    pub(crate) fn instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        interpolate_actors(&self.motions, alpha)
    }
    /// 把一只直接摆到 `pose`，不插值。
    pub(crate) fn put(&mut self, id: u64, pose: ActorPose) {
        self.records.entry(id).and_modify(|r| r.pose = pose);
        for m in self.motions.iter_mut().filter(|m| m.id == id) {
            (m.prev_pos_mm, m.curr_pos_mm) = (pose.pos_mm, pose.pos_mm);
            (m.prev_yaw_mdeg, m.curr_yaw_mdeg) = (pose.yaw_mdeg, pose.yaw_mdeg);
        }
    }
    /// 上次与这次位姿之间走到了几成。
    pub(crate) fn blend(&self) -> f32 {
        self.alpha
    }
    pub(crate) fn interpolate(&mut self, dt: f32) -> f32 {
        self.alpha = (self.alpha + dt.max(0.) * 4.).min(1.);
        self.alpha
    }
}
pub(crate) fn chunk(mm: [i32; 3]) -> ChunkPos {
    let [x, y, z] = mm.map(|v| v.div_euclid(1000 * CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

impl VoxelGame {
    /// 更新完整可见生物集合和环境。只在本次连接的递增序号下安装。
    pub fn apply_remote_wildlife(
        &mut self,
        serial: u64,
        revision: u64,
        env: Environment,
        actors: impl IntoIterator<Item = RemoteActor>,
    ) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        if serial <= state.serial {
            return;
        }
        state.serial = serial;
        if revision > state.revision {
            self.env.env = env;
            state.revision = revision;
        }
        let previous = std::mem::take(&mut state.records);
        let prev_alpha = state.alpha;
        let prev_motions: BTreeMap<u64, ActorMotion> =
            state.motions.drain(..).map(|m| (m.id, m)).collect();
        let prev_hurt = std::mem::take(&mut state.hurt_seqs);
        state.alpha = 0.;
        state.crew.begin();
        for mut a in actors {
            parked::hold(&mut self.vehicles.parked, &mut a);
            if state.crew.take(&a) {
                continue;
            }
            let Some(kind) = self.dim.actors.kind_table().handle(&a.kind) else {
                continue;
            };
            let Some(spec) = self.dim.actors.spec(kind) else {
                continue;
            };
            state.hurt_seqs.insert(a.id, a.hurt_seq);
            let pose = ActorPose {
                pos_mm: a.pos_mm,
                vel_mm_s: a.vel_mm_s,
                yaw_mdeg: a.yaw_mdeg,
            };
            let prev_pos_mm = match prev_motions.get(&a.id) {
                Some(m) if prev_alpha < 1.0 => std::array::from_fn(|i| {
                    let from = i64::from(m.prev_pos_mm[i]);
                    let to = i64::from(m.curr_pos_mm[i]);
                    (from + ((to - from) as f32 * prev_alpha).round() as i64) as i32
                }),
                _ => previous
                    .get(&a.id)
                    .map_or(pose.pos_mm, |old| old.pose.pos_mm),
            };
            let old_yaw = previous.get(&a.id).map(|old| old.pose.yaw_mdeg);
            let prev_yaw_mdeg = old_yaw.unwrap_or(pose.yaw_mdeg);
            state.records.insert(
                a.id,
                ActorRecord {
                    id: a.id,
                    kind,
                    pose,
                    residency: spec.residency,
                    next_turn_ms: u64::MAX,
                },
            );
            state.motions.push(ActorMotion {
                id: a.id,
                kind_name: a.kind,
                prev_pos_mm,
                curr_pos_mm: a.pos_mm,
                prev_yaw_mdeg,
                curr_yaw_mdeg: a.yaw_mdeg,
                half_width_mm: spec.half_width_mm,
                height_mm: spec.height_mm,
            });
        }
        let next_hurt = &state.hurt_seqs;
        let records = &state.records;
        self.dim
            .actors
            .motions
            .sync_remote_hurt(&prev_hurt, next_hurt, |id| {
                records
                    .get(&id)
                    .map(|r| r.pose.pos_mm.map(|v| v as f32 / 1_000.0))
            });
        state
            .deaths
            .remember_missing(previous, records, &self.dim.actors);
    }
    /// 在一次帧边界同时替换地形和所属掉落。旧区块清空不能误删已经迁出的物品。
    pub fn apply_remote_scene(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        terrain: Chunk,
        drops: impl IntoIterator<Item = RemoteDrop>,
    ) {
        self.apply_remote_scene_for_box(pos, revision, terrain, drops, None);
    }
    /// 与 [Self::apply_remote_scene] 一样装入权威场景。窗口开着的吸物箱附近若有掉落
    /// 消失或变少，通知宿主合并刷新请求。仅移动、加量、旧版或远处的场景不触发。
    pub fn apply_remote_scene_for_box(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        terrain: Chunk,
        drops: impl IntoIterator<Item = RemoteDrop>,
        _open_box: Option<BlockPos>,
    ) -> bool {
        #[cfg(feature = "factory")]
        let watch = _open_box.filter(|&at| self.is_vacuum_chest(at)).map(|p| {
            (
                [p.x, p.y, p.z],
                mw_logistics::logistics_misc_later::VACUUM_RANGE as u32,
            )
        });
        #[cfg(not(feature = "factory"))]
        let watch: Option<([i32; 3], u32)> = None;
        let Some(state) = &mut self.remote_life else {
            return false;
        };
        if state.scenes.get(&pos).is_some_and(|r| *r > revision) {
            return false;
        }
        let items = &self.dim.simulation.state().base.items;
        state.scenes.insert(pos, revision);
        let old = replace_chunk_drops(state, pos, revision, items, drops, watch);
        let reduced = old.into_iter().any(|(id, count)| {
            state
                .drops
                .get(&id)
                .is_none_or(|(_, _, pile)| pile.count < count)
        });
        self.apply_remote_chunk(pos, terrain);
        reduced && self.remote_vacuum_publication(revision, _open_box)
    }

    /// 短暂的掉落可能在两份场景之间就已入箱。在线列表携带的全局发布号也包含这些提交。
    /// 只在窗口开着吸物箱且见到新发布号时请求一次内容，与场景差量共享去重记录。
    pub fn remote_vacuum_publication(
        &mut self,
        revision: u64,
        _open_box: Option<BlockPos>,
    ) -> bool {
        let Some(state) = &mut self.remote_life else {
            return false;
        };
        if revision <= state.vacuum_revision {
            return false;
        }
        state.vacuum_revision = revision;
        #[cfg(feature = "factory")]
        {
            _open_box.is_some_and(|at| self.is_vacuum_chest(at))
        }
        #[cfg(not(feature = "factory"))]
        {
            false
        }
    }
    /// 授权撤销后清理区块及其剩余驻留。
    pub fn revoke_remote_scene(&mut self, pos: ChunkPos) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        state.scenes.remove(&pos);
        state.spectacles.remove(&pos);
        if state
            .chest
            .as_ref()
            .is_some_and(|(at, _, _)| at.chunk() == pos)
        {
            state.chest = None;
        }
        state.drops.retain(|_, (p, _, _)| *p != pos);
        state.drop_meta.retain(|_, e| e.chunk != pos);
        let revoked = state.deaths.revoke_chunk(
            pos,
            &mut state.records,
            &mut state.motions,
            &mut state.hurt_seqs,
        );
        state.crew.forget(pos);
        self.forget_remote_chunk(pos);
        for id in revoked {
            self.dim.actors.motions.forget_actor(id);
        }
    }
    /// 切换连接时放弃跨连接的修订和驻留，保留最后一份冻结的天空。
    pub fn reset_remote_life(&mut self) {
        if let Some(state) = &mut self.remote_life {
            *state = RemoteLife::default();
            self.forget_vehicles();
        }
    }
}
