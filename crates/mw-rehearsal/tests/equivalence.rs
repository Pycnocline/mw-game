//! 预演与原地继续运行一致：发电机、粉碎机、管线、箱子一排，运行到 3 秒拍快照，
//! 快照经编码解码装回后再跑 17 秒，库存与机器状态和不拍照一直跑到 20 秒相同。
//! 预期值由配方手算：粉碎机每批 2 矿出 3 粉，8 矿共 12 粉。

use mw_factory_host::{ChestSource, FactoryState, SourceSlot};
use mw_mod_logistics::site::Containers;
use mw_rehearsal::{block_table, capture, catalog, Capture, Change, Rehearsal, Snapshot};
use mw_runtime::{PackManifest, PackPlan};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const O: BlockPos = BlockPos::new(2, 4, 8);
const STEP: u64 = 50;

fn at(dx: i32) -> BlockPos {
    O.offset([dx, 0, 0])
}

fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}

fn plan() -> PackPlan {
    let all: Vec<PackManifest> = mw_packs::builtin().manifests();
    let ordered = ["machine", "logistics", "structure", "power", "fluidfield"]
        .iter()
        .map(|id| *all.iter().find(|m| m.id == *id).unwrap())
        .collect();
    PackPlan { ordered }
}

struct Live<'a>(&'a Containers, BTreeMap<[i32; 3], Vec<Option<SourceSlot>>>);

impl ChestSource for Live<'_> {
    fn slots(&self, pos: [i32; 3]) -> Option<Vec<Option<SourceSlot>>> {
        self.1.get(&pos).cloned()
    }
    fn write(
        &mut self,
        _: [i32; 3],
        _: usize,
        _: &[(usize, Option<(u32, u32)>)],
    ) -> Vec<(u32, u32)> {
        unreachable!("拍快照不写箱子 {}", self.0.stack_limit())
    }
}

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn open() -> Self {
        let reg = registry();
        let (items, recipes) = catalog(&plan()).unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            reg,
            world,
            state,
            chests,
        };
        let line = [
            "generator",
            "cable",
            "crusher",
            "pipe_t0",
            "pipe_t0",
            "chest",
        ];
        for (dx, name) in line.iter().enumerate() {
            let id = s.reg.lookup(&format!("base:{name}")).unwrap();
            s.world.set_block(at(dx as i32), id);
        }
        s.step(0);
        assert!(s.state.conduits.set_arrow(&s.world, at(4), at(5)));
        s.step(0);
        assert_eq!(s.state.industry.add_fuel(at(0), "coal", 64), 64);
        let ore = s.state.industry.items().id("copper_ore").unwrap().0;
        s.state
            .industry
            .with_machine(at(2), |m| m.input.insert(ore, 8))
            .unwrap();
        s
    }

    fn step(&mut self, ms: u64) {
        let events = self.world.drain_events();
        self.state
            .on_events_with_chests(&self.world, &events, &events, &mut self.chests);
        self.state.advance(ms).unwrap();
    }

    fn run(&mut self, ms: u64) {
        for _ in 0..ms / STEP {
            self.step(STEP);
        }
    }

    fn chest(&mut self) -> Vec<Option<SourceSlot>> {
        let chest = self.chests.chest_at(&self.world, at(5)).unwrap();
        let c = chest.read().unwrap();
        c.slots()
            .iter()
            .map(|s| s.map(|s| SourceSlot::Plain(s.item, s.count)))
            .collect()
    }

    fn snapshot(&mut self) -> Snapshot {
        let slots = self.chest();
        let mut source = BTreeMap::new();
        source.insert([at(5).x, at(5).y, at(5).z], slots);
        let source = Live(&self.chests, source);
        let chests = &self.chests;
        capture(Capture {
            state: &mut self.state,
            world: &self.world,
            blocks: &block_table(&self.reg),
            is_container: &|id| chests.is_container_block(id),
            plan: &plan(),
            seed: 1,
            chests: &source,
        })
        .unwrap()
    }

    fn powder(&mut self) -> u64 {
        let id = self.state.industry.items().id("copper_dust").unwrap().0;
        let stored: u64 = self
            .chest()
            .iter()
            .flatten()
            .map(|s| match s {
                SourceSlot::Plain(i, n) if *i == id => u64::from(*n),
                _ => 0,
            })
            .sum();
        let held = self
            .state
            .industry
            .read_machine(at(2), |m| m.output.count(id))
            .unwrap();
        stored + u64::from(held)
    }
}

#[test]
fn rehearsal_matches_the_factory_that_kept_running() {
    let mut live = Site::open();
    live.run(3_000);
    assert!(live.powder() < 12, "拍照时活还没干完");
    let bytes = live.snapshot().encode();
    let snap = Snapshot::decode(&bytes).unwrap();
    assert_eq!(snap.encode(), bytes);

    let mut preview = Rehearsal::load(&snap).unwrap();
    preview.run(17_000, STEP).unwrap();
    live.run(17_000);

    let report = preview.report();
    assert_eq!(report.elapsed_ms, 17_000);
    assert_eq!(report.totals.get("copper_dust"), Some(&live.powder()));
    assert_eq!(live.powder(), 12);
    assert_eq!(report.totals.get("copper_ore"), None);
    let crusher = report
        .machines
        .iter()
        .find(|m| m.block == "base:crusher")
        .unwrap();
    let real = live.state.machine_window(at(2), 0).unwrap();
    assert_eq!((crusher.state, crusher.reason), (real.state, real.reason));
}

#[test]
fn a_refused_change_leaves_the_preview_alone_and_bad_bytes_are_rejected() {
    let mut live = Site::open();
    let snap = live.snapshot();
    let mut preview = Rehearsal::load(&snap).unwrap();
    let before = preview.report();
    let change = Change::Recipe {
        at: [99, 99, 99],
        recipe: None,
    };
    assert!(preview.apply(&change).is_err());
    assert_eq!(preview.report(), before);
    let bytes = snap.encode();
    assert!(Snapshot::decode(&bytes[..bytes.len() - 1]).is_err());
    assert!(Snapshot::decode(b"nope").is_err());
}
