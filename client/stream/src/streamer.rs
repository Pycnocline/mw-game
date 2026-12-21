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
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use report::{QueuePeaks, StreamStats, StreamTimings, StreamUpdate, WaitStats};

/// 一帧里收工作线程结果的时间预算。
const COLLECT_BUDGET: Duration = Duration::from_micros(2500);

enum Msg {
    Generated(ChunkPos, Option<Chunk>),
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
    wanting_mesh: mesh_queue::MeshQueue,
    interactive_dirty: HashSet<ChunkPos>,
    waiting_light: BTreeSet<ChunkPos>,
    light_resume: usize,
    latest: HashMap<ChunkPos, u64>,
    /// 每个区块现有（或在途）网格的合并步长，1 为细网格。
    mesh_step: HashMap<ChunkPos, i32>,
    meshing: usize,
    lighting: HashMap<ChunkPos, u64>,
    light_busy: HashMap<ChunkPos, u32>,
    live: HashSet<ChunkPos>,
    revoked: Vec<[i32; 3]>,
    serial: u64,
    center: ChunkPos,
    facing: [f32; 2],
    /// 上次检查网格步长时的中心区块。
    tiered_at: ChunkPos,
    /// 上次规划时的中心区块，和规划节流。
    planned_at: ChunkPos,
    /// 创建时是否开了粗网格；细节距离再大把环清空时也要记得。
    lod_enabled: bool,
    load_offsets: Vec<[i32; 3]>,
    offsets_radii: (i32, i32),
    load_cursor: usize,
    plan_gate: budget::PlanGate,
    timings: StreamTimings,
    metrics: metrics::StreamMetrics,
    worker_ns: Arc<[AtomicU64; 6]>,
}

impl ChunkStreamer {
    pub fn new(
        source: Arc<dyn ChunkSource + Send + Sync>,
        registry: Registry,
        mesher: Arc<dyn ChunkMesher + Send + Sync>,
        mut cfg: StreamConfig,
    ) -> Self {
        let pool = Pool::new(cfg.threads);
        cfg.threads = pool.threads();
        let (tx, rx) = channel();
        let lod_enabled = !cfg.lod.is_empty();
        let offsets_radii = (cfg.radius_h, cfg.radius_v);
        let load_offsets = ChunkLoader::sorted_offsets(offsets_radii.0, offsets_radii.1);
        ChunkStreamer {
            world: World::new(),
            registry,
            slots: Arc::new(mw_scene::voxel::world_mesh::narrow_slot),
            source,
            mesher,
            loader: ChunkLoader::new(cfg.radius_h, cfg.radius_v),
            pool,
            cfg,
            tx,
            rx,
            generating: HashSet::new(),
            arrived: VecDeque::new(),
            wanting_mesh: mesh_queue::MeshQueue::new(ChunkPos::new(0, 0, 0)),
            interactive_dirty: HashSet::new(),
            waiting_light: BTreeSet::new(),
            light_resume: 0,
            latest: HashMap::new(),
            mesh_step: HashMap::new(),
            meshing: 0,
            lighting: HashMap::new(),
            light_busy: HashMap::new(),
            live: HashSet::new(),
            revoked: Vec::new(),
            serial: 0,
            center: ChunkPos::new(0, 0, 0),
            facing: [0.; 2],
            tiered_at: ChunkPos::new(i32::MIN, 0, 0),
            planned_at: ChunkPos::new(i32::MIN, 0, 0),
            lod_enabled,
            load_offsets,
            offsets_radii,
            load_cursor: 0,
            plan_gate: budget::PlanGate::default(),
            timings: StreamTimings::default(),
            metrics: metrics::StreamMetrics::default(),
            worker_ns: Arc::default(),
        }
    }

    /// 换用渲染器的槽位映射。默认把编号截成 16 位。
    pub fn with_slots(mut self, slots: SlotMap) -> Self {
        self.slots = slots;
        self
    }

    /// 运行中改视距和细节距离：水平半径和粗网格环一起换，下一次 `update` 起生效，
    /// 已加载的区块按新环重新网格化，超出新半径的区块随后卸载。
    /// 创建时没有开粗网格的流式加载保持关闭。
    pub fn set_view(&mut self, radius_h: i32, detail: i32) {
        let radius_h = radius_h.max(2);
        self.cfg.radius_h = radius_h;
        self.cfg.lod = if self.lod_enabled {
            crate::lod::rings_for(radius_h, detail)
        } else {
            Vec::new()
        };
        self.loader.radius_h = radius_h;
        self.refresh_load_offsets();
        self.load_cursor = 0;
        self.tiered_at = ChunkPos::new(i32::MIN, 0, 0);
        // 视距变了要马上重新规划，不等节流的间隔。
        self.planned_at = ChunkPos::new(i32::MIN, 0, 0);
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

    /// 推进一步。`eye` 是玩家的世界坐标。每帧调用一次，耗时由 [`StreamConfig`] 限定。
    pub fn update(&mut self, eye: BlockPos) -> StreamUpdate {
        self.center = eye.chunk();
        let mut out = StreamUpdate::default();
        out.removed.append(&mut self.revoked);
        let t = Instant::now();
        let moved = self.center != self.planned_at;
        if moved {
            self.planned_at = self.center;
            self.load_cursor = 0;
        }
        if self.plan_gate.due(moved) {
            let unload = self.loader.plan_unload(&self.world, self.center_block());
            self.unload(&unload, &mut out);
            if self.load_cursor >= self.load_offsets.len() {
                self.load_cursor = 0;
            }
        }
        self.timings.plan += t.elapsed();
        // 先卸载再收结果：刚卸载的区块若有网格在这一帧做完，就不会撤下又重新上屏。
        let t = Instant::now();
        self.collect(&mut out);
        self.timings.collect += t.elapsed();
        let s = self.stats();
        self.metrics.record_peaks(s);
        let t = Instant::now();
        self.request_generation_cursor();
        let s = self.stats();
        self.metrics.record_peaks(s);
        self.timings.plan += t.elapsed();
        let t = Instant::now();
        self.insert_arrived();
        self.timings.insert += t.elapsed();
        let t = Instant::now();
        self.request_light();
        self.timings.light += t.elapsed();
        let t = Instant::now();
        self.retier();
        self.request_meshes(&mut out);
        self.timings.meshes += t.elapsed();
        let s = self.stats();
        self.metrics.record_peaks(s);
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
                Msg::Generated(pos, Some(chunk)) => self.arrived.push_back((pos, chunk)),
                Msg::Generated(pos, None) => {
                    self.generating.remove(&pos);
                }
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
                    self.metrics.on_meshed(pos);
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
            self.interactive_dirty.remove(&pos);
            self.waiting_light.remove(&pos);
            self.metrics.on_unloaded(pos);
            if self.live.remove(&pos) {
                out.removed.push([pos.x, pos.y, pos.z]);
            }
        }
    }
}

mod budget;
mod jobs;
mod light_jobs;
mod mesh_jobs;
mod mesh_queue;
mod metrics;
mod report;
