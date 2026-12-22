//! 世界读写泵：站点排读写请求，宿主执行并答复。手算期望：
//! 世界里站点在 (1,2,3)，脚下 (1,1,3) 是 stone，东侧 (2,2,3) 是 air。
//! 一次 scan：读 [脚下, 东侧] 得 stone、air；站点见脚下是 stone 就排一条写（脚下换 brick，要求原为 stone）。
//! 第二次泵：执行写，脚下变 brick，答复 1，painted=1。再泵：没有请求。
//! 失败路径：脚下已是 brick 时再排 paint，原方块不符，答复 0，failed=1，方块不变。
//! run_world 只读世界、返回改动：同一次调用里读与写两轮都跑完，世界本身不变。
//! 读档：scan 排好、未泵就存档，读回后泵仍答复同一条读请求。

use mw_factory_host::{SiteBinding, SiteHost, WorldAccess};
use mw_runtime::sites::world_link::{Outbox, WorldRequest, WorldRequests};
use mw_runtime::sites::{Site, SiteViews, Sites};
use mw_runtime::{BuildError, Builder, MemoryStore, Module, ModuleSet};
use mw_world::{BlockDef, BlockPos, Chunk, ChunkPos, Registry, World, WorldEvent, AIR};
use std::collections::BTreeMap;

#[derive(Clone, Default)]
struct Painter {
    out: Outbox,
    painted: u32,
    failed: u32,
}

#[derive(Clone, PartialEq, Debug)]
struct PainterView {
    painted: u32,
    failed: u32,
    requests: Vec<WorldRequest>,
}

impl WorldRequests for PainterView {
    fn world_requests(&self) -> Vec<WorldRequest> {
        self.requests.clone()
    }
}

impl Site for Painter {
    const ID: &'static str = "base:test_painter";
    type View = PainterView;
    fn place(_: &[&str]) -> Result<Self, String> {
        Ok(Self::default())
    }
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        match op {
            "scan" => {
                self.out.read(vec![[0, -1, 0], [1, 0, 0]])?;
            }
            "paint" => {
                let from: &str = args.first().copied().unwrap_or("base:stone");
                self.out.write([0, -1, 0], "base:brick", Some(from))?;
            }
            "world" => {
                let (_, names) = self.out.take_read(args)?;
                if names[0] == "base:stone" {
                    self.out
                        .write([0, -1, 0], "base:brick", Some("base:stone"))?;
                }
            }
            "done" => {
                let (_, ok) = self.out.take_write(args)?;
                if ok {
                    self.painted += 1;
                } else {
                    self.failed += 1;
                }
            }
            _ => return Err("不认识的操作".into()),
        }
        Ok(Vec::new())
    }
    fn delay_ms(&self, _: u64) -> Option<std::num::NonZeroU64> {
        None
    }
    fn advance(&mut self, _: u64, _: u64, _: u64) -> bool {
        false
    }
    fn view(&self) -> PainterView {
        PainterView {
            painted: self.painted,
            failed: self.failed,
            requests: self.out.pending().to_vec(),
        }
    }
    fn encode(&self) -> Vec<u8> {
        let mut b = Vec::new();
        b.extend(self.painted.to_le_bytes());
        b.extend(self.failed.to_le_bytes());
        self.out.encode_into(&mut b);
        b
    }
    fn decode(b: &[u8]) -> Result<Self, String> {
        let mut rest = b;
        let (p, f) = rest.split_at_checked(8).ok_or("长度错误")?;
        rest = f;
        Ok(Self {
            painted: u32::from_le_bytes(p[..4].try_into().unwrap()),
            failed: u32::from_le_bytes(p[4..].try_into().unwrap()),
            out: Outbox::decode_from(&mut rest)?,
        })
    }
}

struct PainterModule;
impl Module for PainterModule {
    fn id(&self) -> &'static str {
        Painter::ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(Sites::<Painter>::new(b.seed()))
    }
}

#[derive(Default)]
struct Grid(BTreeMap<(i32, i32, i32), String>);

impl WorldAccess for Grid {
    fn block_name(&self, p: BlockPos) -> Option<String> {
        self.0.get(&(p.x, p.y, p.z)).cloned()
    }
    fn set_block(&mut self, p: BlockPos, name: &str) -> bool {
        self.0.insert((p.x, p.y, p.z), name.to_owned());
        true
    }
}

const POS: BlockPos = BlockPos::new(1, 2, 3);
const BINDING: SiteBinding = SiteBinding {
    block: "base:painter_block",
    target: Painter::ID,
    place_args: "",
};

fn host(reg: &Registry) -> SiteHost {
    let mut modules = ModuleSet::new();
    modules.add(PainterModule);
    SiteHost::new(&modules, &[BINDING], reg).unwrap()
}

fn view(h: &SiteHost) -> (u32, u32, usize) {
    let v = h.snapshot::<SiteViews<PainterView>>().unwrap();
    let v = v.get(&mw_runtime::BlockPos::new(1, 2, 3)).unwrap();
    (v.painted, v.failed, v.requests.len())
}

fn setup() -> (Registry, SiteHost, Grid) {
    let mut reg = Registry::new();
    let block = reg.register(BlockDef::solid(BINDING.block, 0)).unwrap();
    let mut h = host(&reg);
    h.apply(
        &World::new(),
        &[WorldEvent::BlockChanged {
            pos: POS,
            old: AIR,
            new: block,
        }],
    );
    let mut g = Grid::default();
    g.0.insert((1, 1, 3), "base:stone".into());
    g.0.insert((2, 2, 3), "base:air".into());
    (reg, h, g)
}

#[test]
fn scan_then_paint_runs_through_the_pump() {
    let (_, mut h, mut g) = setup();
    h.command(Painter::ID, "scan", POS, "").unwrap();
    assert_eq!(view(&h), (0, 0, 1));
    assert_eq!(h.pump_world::<PainterView>(Painter::ID, &mut g), 1);
    assert_eq!(view(&h), (0, 0, 1), "读答复后站点排了写请求");
    assert_eq!(h.pump_world::<PainterView>(Painter::ID, &mut g), 1);
    assert_eq!(view(&h), (1, 0, 0));
    assert_eq!(g.0[&(1, 1, 3)], "base:brick");
    assert_eq!(h.pump_world::<PainterView>(Painter::ID, &mut g), 0);
}

#[test]
fn write_with_wrong_expectation_fails_without_touching_the_world() {
    let (_, mut h, mut g) = setup();
    g.0.insert((1, 1, 3), "base:brick".into());
    h.command(Painter::ID, "paint", POS, "base:stone").unwrap();
    h.pump_world::<PainterView>(Painter::ID, &mut g);
    assert_eq!(view(&h), (0, 1, 0));
    assert_eq!(g.0[&(1, 1, 3)], "base:brick");
}

#[test]
fn pending_requests_survive_save_and_load() {
    let (reg, mut h, mut g) = setup();
    h.command(Painter::ID, "scan", POS, "").unwrap();
    let mut store = MemoryStore::default();
    h.save(&mut store).unwrap();
    let mut back = host(&reg);
    back.load(&mut store).unwrap();
    assert_eq!(view(&back), (0, 0, 1));
    back.pump_world::<PainterView>(Painter::ID, &mut g);
    back.pump_world::<PainterView>(Painter::ID, &mut g);
    assert_eq!(view(&back), (1, 0, 0));
}

#[test]
fn unloaded_cells_read_as_question_mark() {
    let (_, mut h, mut g) = setup();
    g.0.remove(&(1, 1, 3));
    h.command(Painter::ID, "scan", POS, "").unwrap();
    h.pump_world::<PainterView>(Painter::ID, &mut g);
    // 脚下读不到，站点不排写请求。
    assert_eq!(view(&h), (0, 0, 0));
}

#[test]
fn run_world_returns_edits_without_writing_the_world() {
    let mut reg = Registry::new();
    let block = reg.register(BlockDef::solid(BINDING.block, 0)).unwrap();
    let stone = reg.register(BlockDef::solid("base:stone", 0)).unwrap();
    let brick = reg.register(BlockDef::solid("base:brick", 0)).unwrap();
    let mut h = host(&reg);
    h.set_world_sites(vec![(
        Painter::ID,
        mw_runtime::sites::world_link::collect::<PainterView>,
    )]);
    h.apply(
        &World::new(),
        &[WorldEvent::BlockChanged {
            pos: POS,
            old: AIR,
            new: block,
        }],
    );
    let below = BlockPos::new(1, 1, 3);
    let mut world = World::new();
    let mut chunk = Chunk::filled(AIR);
    chunk.set(below.local(), stone);
    world.insert_chunk(ChunkPos::new(0, 0, 0), chunk);
    h.command(Painter::ID, "scan", POS, "").unwrap();
    assert_eq!(h.run_world(&world), vec![(below, brick)]);
    assert_eq!(view(&h), (1, 0, 0));
    assert_eq!(mw_world::BlockAccess::block(&world, below), Some(stone));
    assert!(h.run_world(&world).is_empty());
}
