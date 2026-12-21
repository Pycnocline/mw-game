//! 远端只读投影。生物、掉落分别用独立编号空间，表现插值不改权威位姿。
use crate::VoxelGame;
use mw_mod_drops::ItemDrop;
use mw_runtime::{ActorPose, ActorRecord};
use mw_scene::voxel::actors::{interpolate_actors, ActorMotion, ActorRenderInstance};
use mw_world::{environment::Environment, Chunk, ChunkPos, CHUNK_SIZE};
use std::collections::BTreeMap;

/// 一个已解析稳定种类名的远端生物。
pub struct RemoteActor {
    /// 世界内生物编号。
    pub id: u64,
    /// 种类名。
    pub kind: String,
    /// 毫米坐标。
    pub pos_mm: [i32; 3],
    /// 毫米每秒速度。
    pub vel_mm_s: [i32; 3],
    /// 毫度朝向。
    pub yaw_mdeg: i32,
}
/// 与地形同版的掉落物。
pub struct RemoteDrop {
    /// 掉落编号。
    pub id: u64,
    /// 毫米坐标。
    pub pos_mm: [i32; 3],
    /// 物品键。
    pub item: String,
    /// 数量。
    pub count: u32,
}

#[derive(Default)]
pub(crate) struct RemoteLife {
    pub(crate) records: BTreeMap<u64, ActorRecord>,
    motions: Vec<ActorMotion>,
    pub(crate) drops: BTreeMap<u64, (ChunkPos, u64, ItemDrop)>,
    scenes: BTreeMap<ChunkPos, u64>,
    revision: u64,
    serial: u64,
    alpha: f32,
    /// 服务端最近回来的管里在途货位置。
    #[cfg(feature = "factory")]
    pub(crate) cargo: Vec<mw_factory_host::CargoMark>,
    /// 这份在途货收到的时刻，插值用。
    #[cfg(feature = "factory")]
    pub(crate) cargo_at: Option<std::time::Instant>,
}
impl RemoteLife {
    pub(crate) fn instances(&self, alpha: f32) -> Vec<ActorRenderInstance> {
        interpolate_actors(&self.motions, alpha)
    }
    pub(crate) fn interpolate(&mut self, dt: f32) -> f32 {
        self.alpha = (self.alpha + dt.max(0.) * 4.).min(1.);
        self.alpha
    }
}
fn chunk(mm: [i32; 3]) -> ChunkPos {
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
        state.motions.clear();
        state.alpha = 0.;
        for a in actors {
            let Some(kind) = self.dim.actors.kind_table().handle(&a.kind) else {
                continue;
            };
            let Some(spec) = self.dim.actors.spec(kind) else {
                continue;
            };
            let pose = ActorPose {
                pos_mm: a.pos_mm,
                vel_mm_s: a.vel_mm_s,
                yaw_mdeg: a.yaw_mdeg,
            };
            let prev = previous.get(&a.id).map_or(pose, |old| old.pose);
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
                prev_pos_mm: prev.pos_mm,
                curr_pos_mm: a.pos_mm,
                prev_yaw_mdeg: prev.yaw_mdeg,
                curr_yaw_mdeg: a.yaw_mdeg,
                half_width_mm: spec.half_width_mm,
                height_mm: spec.height_mm,
            });
        }
    }
    /// 在一次帧边界同时替换地形和所属掉落。旧区块清空不能误删已经迁出的物品。
    pub fn apply_remote_scene(
        &mut self,
        pos: ChunkPos,
        revision: u64,
        terrain: Chunk,
        drops: impl IntoIterator<Item = RemoteDrop>,
    ) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        if state.scenes.get(&pos).is_some_and(|r| *r > revision) {
            return;
        }
        let items = &self.dim.simulation.state().base.items;
        state.scenes.insert(pos, revision);
        state.drops.retain(|_, (p, _, _)| *p != pos);
        for d in drops {
            if chunk(d.pos_mm) != pos
                || state
                    .drops
                    .get(&d.id)
                    .is_some_and(|(_, r, _)| *r >= revision)
            {
                continue;
            }
            let key = d.item.strip_prefix("base:").unwrap_or(&d.item);
            let item = items.id(key).map_or(u32::MAX, |id| id.0);
            state.drops.insert(
                d.id,
                (
                    pos,
                    revision,
                    ItemDrop {
                        id: d.id,
                        pos: d.pos_mm.map(|n| n as f32 / 1000.),
                        vel: [0.; 3],
                        item,
                        count: d.count,
                        age: 0.,
                        delay: 0.,
                    },
                ),
            );
        }
        self.apply_remote_chunk(pos, terrain);
    }
    /// 授权撤销后清理区块及其剩余驻留。
    pub fn revoke_remote_scene(&mut self, pos: ChunkPos) {
        let Some(state) = &mut self.remote_life else {
            return;
        };
        state.scenes.remove(&pos);
        state.drops.retain(|_, (p, _, _)| *p != pos);
        state.records.retain(|_, rec| chunk(rec.pose.pos_mm) != pos);
        state.motions.retain(|a| chunk(a.curr_pos_mm) != pos);
        for m in &mut state.motions {
            if chunk(m.prev_pos_mm) == pos {
                m.prev_pos_mm = m.curr_pos_mm;
                m.prev_yaw_mdeg = m.curr_yaw_mdeg;
            }
        }
        self.forget_remote_chunk(pos);
    }
    /// 切换连接时放弃跨连接的修订和驻留，保留最后一份冻结的天空。
    pub fn reset_remote_life(&mut self) {
        if let Some(state) = &mut self.remote_life {
            *state = RemoteLife::default();
        }
    }
}
