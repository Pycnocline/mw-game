//! 区块流式加载：玩家周围的区块在工作线程生成和网格化，主线程只做放入世界、
//! 光照和结果收取。输出是渲染器能直接上传的 [`ChunkMesh`] 与待移除的区块键。

pub use crate::config::StreamConfig;
use crate::pool::Pool;
use mw_scene::voxel::{ChunkMesh, MeshPart};
use mw_world::{
    BlockPos, BlockRegistry, Chunk, ChunkLoader, ChunkMesher, ChunkPos, ChunkSource, RegionLight,
    World,
};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// 一次 `update` 的输出。
#[derive(Debug, Default)]
pub struct StreamUpdate {
    /// 新建或重建的区块网格，修订号比之前交出的更高。
    pub meshes: Vec<ChunkMesh>,
    /// 不再有网格的区块（已卸载或变为全空）。
    pub removed: Vec<[i32; 3]>,
    /// 被卸载且改过的区块，调用方必须保存，否则改动会丢。区块内容是卸载时的最终状态。
    pub evicted: Vec<(ChunkPos, Chunk)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StreamStats {
    pub loaded: usize,
    pub generating: usize,
    pub waiting_to_insert: usize,
    pub waiting_to_mesh: usize,
    pub meshing: usize,
    pub lighting: usize,
    pub live_meshes: usize,
}

/// 主线程各步骤的累计耗时，用于定位卡顿。
#[derive(Clone, Copy, Debug, Default)]
pub struct StreamTimings {
    /// 工作线程累计耗时（毫秒）与任务数：生成、光照、网格。
    pub worker_ms: [u64; 3],
    pub worker_jobs: [u64; 3],
    pub collect: Duration,
    pub plan: Duration,
    pub insert: Duration,
    pub light: Duration,
    pub meshes: Duration,
}

/// 一帧里收工作线程结果的时间预算。
const COLLECT_BUDGET: Duration = Duration::from_micros(2500);

enum Msg {
    Generated(ChunkPos, Chunk),
    Lit {
        pos: ChunkPos,
        serial: u64,
        region: Box<RegionLight>,
    },
    Meshed {
        pos: ChunkPos,
        serial: u64,
        opaque: MeshPart,
        translucent: MeshPart,
    },
}

type Registry = Arc<dyn BlockRegistry + Send + Sync>;
/// 逻辑贴图编号到渲染器驻留槽位的映射，在工作线程里换算。
pub type SlotMap = Arc<dyn Fn(u32) -> u16 + Send + Sync>;

pub struct ChunkStreamer {
    world: World,
    registry: Registry,
    slots: SlotMap,
    source: Arc<dyn ChunkSource + Send + Sync>,
    mesher: Arc<dyn ChunkMesher + Send + Sync>,
    cfg: StreamConfig,
    loader: ChunkLoader,
    pool: Pool,
    tx: Sender<Msg>,
    rx: Receiver<Msg>,
    generating: HashSet<ChunkPos>,
    arrived: VecDeque<(ChunkPos, Chunk)>,
    wanting_mesh: BTreeSet<ChunkPos>,
    waiting_light: BTreeSet<ChunkPos>,
    latest: HashMap<ChunkPos, u64>,
    /// 每个区块现有（或在途）网格的合并步长，1 为细网格。
    mesh_step: HashMap<ChunkPos, i32>,
    meshing: usize,
    lighting: HashMap<ChunkPos, u64>,
    light_busy: HashMap<ChunkPos, u32>,
    live: HashSet<ChunkPos>,
    serial: u64,
    center: ChunkPos,
    /// 上次检查网格步长时的中心区块。
    tiered_at: ChunkPos,
    /// 上次规划时的中心区块，和规划节流。
    planned_at: ChunkPos,
    plan_gate: budget::PlanGate,
    timings: StreamTimings,
    worker_ns: Arc<[AtomicU64; 6]>,
}

impl ChunkStreamer {
    pub fn new(
        source: Arc<dyn ChunkSource + Send + Sync>,
        registry: Registry,
        mesher: Arc<dyn ChunkMesher + Send + Sync>,
        cfg: StreamConfig,
    ) -> Self {
        let (tx, rx) = channel();
        ChunkStreamer {
            world: World::new(),
            registry,
            slots: Arc::new(mw_scene::voxel::world_mesh::narrow_slot),
            source,
            mesher,
            loader: ChunkLoader::new(cfg.radius_h, cfg.radius_v),
            pool: Pool::new(cfg.threads),
            cfg,
            tx,
            rx,
            generating: HashSet::new(),
            arrived: VecDeque::new(),
            wanting_mesh: BTreeSet::new(),
            waiting_light: BTreeSet::new(),
            latest: HashMap::new(),
            mesh_step: HashMap::new(),
            meshing: 0,
            lighting: HashMap::new(),
            light_busy: HashMap::new(),
            live: HashSet::new(),
            serial: 0,
            center: ChunkPos::new(0, 0, 0),
            tiered_at: ChunkPos::new(i32::MIN, 0, 0),
            planned_at: ChunkPos::new(i32::MIN, 0, 0),
            plan_gate: budget::PlanGate::default(),
            timings: StreamTimings::default(),
            worker_ns: Arc::default(),
        }
    }

    /// 换用渲染器的槽位映射。默认把编号截成 16 位。
    pub fn with_slots(mut self, slots: SlotMap) -> Self {
        self.slots = slots;
        self
    }

    /// 运行中改视距：水平半径和粗网格环一起换，下一次 `update` 起生效，
    /// 已加载的区块按新环重新网格化，超出新半径的区块随后卸载。
    pub fn set_view(&mut self, radius_h: i32) {
        let radius_h = radius_h.max(2);
        self.cfg.radius_h = radius_h;
        self.cfg.lod = if self.cfg.lod.is_empty() {
            Vec::new()
        } else {
            crate::lod::rings_for(radius_h)
        };
        self.loader.radius_h = radius_h;
        self.tiered_at = ChunkPos::new(i32::MIN, 0, 0);
    }

    /// 当前水平加载半径（区块）。
    pub fn view_radius(&self) -> i32 {
        self.cfg.radius_h
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// 编辑世界。改动在下一次 `update` 里转为网格重建。
    pub fn world_mut(&mut self) -> &mut World {
        &mut self.world
    }

    pub fn timings(&self) -> StreamTimings {
        let mut t = self.timings;
        for k in 0..3 {
            t.worker_ms[k] = self.worker_ns[k].load(Ordering::Relaxed) / 1_000_000;
            t.worker_jobs[k] = self.worker_ns[k + 3].load(Ordering::Relaxed);
        }
        t
    }

    pub fn stats(&self) -> StreamStats {
        StreamStats {
            loaded: self.world.loaded_count(),
            generating: self.generating.len() - self.arrived.len(),
            waiting_to_insert: self.arrived.len(),
            waiting_to_mesh: self.wanting_mesh.len(),
            meshing: self.meshing,
            lighting: self.lighting.len(),
            live_meshes: self.live.len(),
        }
    }

    /// 玩家周围已全部加载、网格化并已交出。
    pub fn is_idle(&self) -> bool {
        self.generating.is_empty()
            && self.arrived.is_empty()
            && self.wanting_mesh.is_empty()
            && self.meshing == 0
            && self.lighting.is_empty()
            && self.waiting_light.is_empty()
            && self
                .loader
                .plan(&self.world, self.center_block())
                .load
                .is_empty()
    }

    /// 推进一步。`eye` 是玩家的世界坐标。每帧调用一次，耗时由 [`StreamConfig`] 限定。
    pub fn update(&mut self, eye: BlockPos) -> StreamUpdate {
        self.center = eye.chunk();
        let mut out = StreamUpdate::default();
        let t = Instant::now();
        self.collect(&mut out);
        self.timings.collect += t.elapsed();
        let t = Instant::now();
        let moved = self.center != self.planned_at;
        if self.plan_gate.due(moved) {
            self.planned_at = self.center;
            let plan = self.loader.plan(&self.world, self.center_block());
            self.unload(&plan.unload, &mut out);
            self.request_generation(plan.load);
        }
        self.timings.plan += t.elapsed();
        let t = Instant::now();
        self.insert_arrived();
        self.timings.insert += t.elapsed();
        let t = Instant::now();
        self.request_light();
        self.timings.light += t.elapsed();
        let t = Instant::now();
        self.retier();
        self.request_meshes();
        self.timings.meshes += t.elapsed();
        out
    }

    fn collect(&mut self, out: &mut StreamUpdate) {
        let budget = budget::Budget::new(COLLECT_BUDGET);
        let mut handled = 0;
        loop {
            // 一帧最多花这么久处理工作线程的结果，剩下的留在通道里下一帧再收。
            if handled > 0 && budget.spent() {
                break;
            }
            let Ok(msg) = self.rx.try_recv() else {
                break;
            };
            handled += 1;
            match msg {
                Msg::Generated(pos, chunk) => self.arrived.push_back((pos, chunk)),
                Msg::Lit {
                    pos,
                    serial,
                    region,
                } => self.apply_light(pos, serial, region),
                Msg::Meshed {
                    pos,
                    serial,
                    opaque,
                    translucent,
                } => {
                    self.meshing -= 1;
                    if self.latest.get(&pos) != Some(&serial) || !self.world.is_loaded(pos) {
                        continue;
                    }
                    let key = [pos.x, pos.y, pos.z];
                    if opaque.is_empty() && translucent.is_empty() {
                        if self.live.remove(&pos) {
                            out.removed.push(key);
                        }
                    } else {
                        self.live.insert(pos);
                        out.meshes.push(ChunkMesh {
                            key,
                            revision: serial,
                            opaque,
                            translucent,
                        });
                    }
                }
            }
        }
    }

    fn unload(&mut self, list: &[ChunkPos], out: &mut StreamUpdate) {
        for &pos in list {
            let modified = self.world.is_modified(pos);
            if let Some(chunk) = self.world.remove_chunk(pos) {
                if modified {
                    out.evicted.push((pos, chunk));
                }
            }
            self.latest.remove(&pos);
            self.mesh_step.remove(&pos);
            self.wanting_mesh.remove(&pos);
            self.waiting_light.remove(&pos);
            if self.live.remove(&pos) {
                out.removed.push([pos.x, pos.y, pos.z]);
            }
        }
    }
}

mod budget;
mod jobs;
