//! 区块流式加载：玩家周围的区块在工作线程生成和网格化，主线程只做放入世界、
//! 光照和结果收取。输出是渲染器能直接上传的 [`ChunkMesh`] 与待移除的区块键。

pub use crate::config::StreamConfig;
use crate::pool::Pool;
use mw_coord::Coord;
use mw_scene::voxel::{lamps::Lamp, ChunkMesh, MeshPart};
use mw_world::{
    BlockPos, BlockRegistry, Chunk, ChunkLoader, ChunkMesher, ChunkPos, ChunkSource, RegionLight,
    World,
};
pub use report::{QueuePeaks, StreamStats, StreamTimings, StreamUpdate, WaitStats};
use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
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
        lamps: Vec<Lamp>,
    },
}

type Registry = Arc<dyn BlockRegistry + Send + Sync>;
/// 逻辑贴图编号到渲染器驻留槽位的映射。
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
    /// 每个区块现有（或在途、即将建）的网格的合并步长，1 为细网格。
    mesh_step: HashMap<ChunkPos, i32>,
    /// 只影响画面的附加画法（蓬松树叶、装饰草）的范围与各区块现状。
    finishes: finishes::Finishes,
    meshing: usize,
    lighting: HashMap<ChunkPos, u64>,
    light_busy: HashMap<ChunkPos, u32>,
    live: HashSet<ChunkPos>,
    revoked: Vec<[Coord; 3]>,
    serial: u64,
    center: ChunkPos,
    facing: [f32; 2],
    /// 快速移动时加载优先点相对中心的偏移（区块），见 [`Self::set_motion`]。
    lead: [i32; 3],
    /// 上次检查网格步长时的中心区块。
    tiered_at: ChunkPos,
    /// 上次规划时的中心区块，和规划节流。
    planned_at: ChunkPos,
    /// 创建时是否开了粗网格；细节距离再大把环清空时也要记得。
    lod_enabled: bool,
    load_offsets: Vec<[i32; 3]>,
    offsets_radii: (i32, i32),
    offsets_lead: [i32; 3],
    load_cursor: usize,
    plan_gate: budget::PlanGate,
    depth: depth::Depth,
    watch: watch::Watch,
    tickets: tickets::Tickets,
    groups: group::Groups,
    timings: StreamTimings,
    metrics: metrics::StreamMetrics,
    worker_ns: Arc<[AtomicU64; 6]>,
    pub(crate) clean_cache: crate::clean_cache::CacheSlot,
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
        let clean_cache = crate::clean_cache::CacheSlot::new(cfg.clean_cache_bytes, &*registry);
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
            finishes: finishes::Finishes::default(),
            meshing: 0,
            lighting: HashMap::new(),
            light_busy: HashMap::new(),
            live: HashSet::new(),
            revoked: Vec::new(),
            serial: 0,
            center: ChunkPos::new(0, 0, 0),
            facing: [0.; 2],
            lead: [0; 3],
            tiered_at: ChunkPos::new(Coord::MIN, 0, 0),
            planned_at: ChunkPos::new(Coord::MIN, 0, 0),
            lod_enabled,
            load_offsets,
            offsets_radii,
            offsets_lead: [0; 3],
            load_cursor: 0,
            plan_gate: budget::PlanGate::default(),
            depth: depth::Depth::default(),
            watch: watch::Watch::default(),
            tickets: tickets::Tickets::default(),
            groups: group::Groups::default(),
            timings: StreamTimings::default(),
            metrics: metrics::StreamMetrics::default(),
            worker_ns: Arc::default(),
            clean_cache,
        }
    }

    /// 换渲染器的槽位映射，默认把编号截成 16 位。
    pub fn with_slots(mut self, slots: SlotMap) -> Self {
        self.slots = slots;
        self
    }

    /// 当前水平加载半径（区块）。
    pub fn view_radius(&self) -> i32 {
        self.cfg.radius_h
    }

    /// 水平与垂直加载半径（区块）。
    pub fn view_radii(&self) -> (i32, i32) {
        (self.cfg.radius_h, self.cfg.radius_v)
    }

    pub fn world(&self) -> &World {
        &self.world
    }

    /// 这个区块是不是已经由真方块画着；载入了而里面全是空气的也算。
    pub fn draws(&self, pos: ChunkPos) -> bool {
        self.live.contains(&pos) || self.world.chunk(pos).is_some_and(|c| c.is_empty())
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
        self.depth.tick(t, &self.worker_ns);
        let moved = self.center != self.planned_at;
        if moved {
            self.planned_at = self.center;
            self.load_cursor = 0;
        }
        if self.plan_gate.due(moved) {
            let unload = self.planned_unload();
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
        self.metrics.record_peaks(self.stats());
        let t = Instant::now();
        self.request_generation_cursor();
        self.metrics.record_peaks(self.stats());
        self.timings.plan += t.elapsed();
        let t = Instant::now();
        self.insert_arrived();
        self.timings.insert += t.elapsed();
        let t = Instant::now();
        self.request_light();
        self.timings.light += t.elapsed();
        let t = Instant::now();
        self.retier();
        self.step_group(&mut out);
        self.request_meshes(&mut out);
        self.timings.meshes += t.elapsed();
        self.metrics.record_peaks(self.stats());
        out
    }

    fn collect(&mut self, out: &mut StreamUpdate) {
        let budget = budget::Budget::new(budget::COLLECT);
        let mut handled = 0;
        loop {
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
                    lamps,
                } => {
                    self.meshing -= 1;
                    let current =
                        self.latest.get(&pos) == Some(&serial) && self.world.is_loaded(pos);
                    let grouped = self.groups.answers(pos, serial);
                    if !current {
                        continue;
                    }
                    self.metrics.on_meshed(pos);
                    let key = [i64::from(pos.x), i64::from(pos.y), i64::from(pos.z)];
                    let mesh =
                        (!opaque.is_empty() || !translucent.is_empty()).then_some(ChunkMesh {
                            key,
                            revision: serial,
                            opaque,
                            translucent,
                            lamps,
                        });
                    if grouped {
                        self.groups.keep(pos, mesh);
                    } else {
                        self.show(pos, mesh, out);
                    }
                }
            }
        }
    }
}

mod budget;
mod depth;
mod finishes;
mod group;
mod jobs;
#[cfg(test)]
mod jobs_tests;
mod light_jobs;
mod mesh_jobs;
mod mesh_queue;
mod metrics;
mod motion;
mod report;
mod tickets;
mod tiers;
mod watch;
