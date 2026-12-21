//! 信号件与开关件（同格直连）。预期值手算：强度 = 现量 × 15 ÷ 容量向下取整。
//! 单机箱 27 格 × 64 = 1,728 件；储罐 12,000 毫升。

use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_machine::{Block, MachineView, Status};
use mw_mod_factory::{cover_item, CoverWant};
use mw_mod_logistics::site::Containers;
use mw_save::{SaveError, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const GENERATOR: BlockPos = BlockPos::new(2, 4, 8);
const CABLE: BlockPos = BlockPos::new(3, 4, 8);
const CRUSHER: BlockPos = BlockPos::new(4, 4, 8);
const CHEST: BlockPos = BlockPos::new(5, 4, 8);
const TANK: BlockPos = BlockPos::new(2, 7, 8);

#[derive(Default)]
struct Mem(BTreeMap<String, Vec<u8>>);

impl StateStore for Mem {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, SaveError> {
        Ok(self.0.get(domain).cloned())
    }
    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), SaveError> {
        self.0.insert(domain.to_owned(), bytes.to_vec());
        Ok(())
    }
}

struct Site {
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    /// 发电机、电缆、粉碎机、箱子排成一行，另有一个单独的储罐。
    fn open() -> Self {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items().unwrap();
        let (state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        for (p, name) in [
            (GENERATOR, "generator"),
            (CABLE, "cable"),
            (CRUSHER, "crusher"),
            (CHEST, "chest"),
            (TANK, "tank"),
        ] {
            world.set_block(p, reg.lookup(&format!("base:{name}")).unwrap());
        }
        let chests = Containers::new(&reg, 64);
        let mut s = Self {
            world,
            state,
            chests,
        };
        s.feed();
        assert_eq!(s.state.industry.add_fuel(GENERATOR, "coal", 64), 64);
        s
    }

    fn id(&self, key: &str) -> u32 {
        self.state.industry.items().id(key).unwrap().0
    }

    fn feed(&mut self) {
        let events = self.world.drain_events();
        let lost = self.state.on_events(&self.world, &events, &mut self.chests);
        assert!(lost.is_empty());
    }

    fn run(&mut self, step: u64, total_ms: u64) {
        let mut done = 0;
        while done < total_ms {
            let dt = step.min(total_ms - done);
            self.state.advance(dt).unwrap();
            self.feed();
            done += dt;
        }
    }

    fn set(&mut self, at: BlockPos, face: u8, want: CoverWant<'_>) {
        let spec = cover_item(face, Some(&want));
        assert!(self.state.industry.configurable(at, &spec), "{spec}");
        self.state.industry.configure(at, &spec).unwrap();
        self.feed();
    }

    fn off(&mut self, at: BlockPos, face: u8) {
        let spec = cover_item(face, None);
        self.state.industry.configure(at, &spec).unwrap();
        self.feed();
    }

    fn fill_chest(&mut self, n: u32) {
        let ore = self.id("copper_ore");
        let chest = self.chests.chest_at(&self.world, CHEST).unwrap();
        let gave = chest.write().unwrap().give(Stack {
            item: ore,
            count: n,
        });
        assert_eq!(gave, n);
    }

    fn load_ore(&mut self, n: u32) {
        let ore = self.id("copper_ore");
        let ind = &mut self.state.industry;
        ind.with_machine(CRUSHER, |m| m.input.insert(ore, n))
            .unwrap();
    }

    fn dust(&mut self) -> u32 {
        let dust = self.id("copper_dust");
        let ind = &mut self.state.industry;
        ind.with_machine(CRUSHER, |m| m.output.count(dust)).unwrap()
    }

    fn status(&self) -> Status {
        self.state
            .industry
            .read_machine(CRUSHER, |m| m.status())
            .unwrap()
    }

    fn progress(&self) -> Vec<u64> {
        let ind = &self.state.industry;
        ind.read_machine(CRUSHER, |m| {
            m.batches().iter().map(|b| b.progress_ms).collect()
        })
        .unwrap()
    }
}

#[test]
fn a_stock_signal_follows_the_container_at_each_tick() {
    let mut s = Site::open();
    s.set(CHEST, 2, CoverWant::Signal("stock"));
    assert_eq!(s.state.industry.signal_at(CHEST), 0);
    s.fill_chest(864);
    // 下一拍之前仍是上次取样。
    s.run(50, 200);
    assert_eq!(s.state.industry.signal_at(CHEST), 0);
    s.run(50, 50);
    // 864 × 15 ÷ 1728 = 7.5。
    assert_eq!(s.state.industry.signal_at(CHEST), 7);
    assert_eq!(s.state.industry.signal_around(CRUSHER), 7);
    assert_eq!(s.state.industry.signal_at(CRUSHER), 0);
}

#[test]
fn a_tank_signal_reads_the_fluid_level() {
    let mut s = Site::open();
    let tank = s.chests.tanks().tank_at(&s.world, TANK).unwrap();
    assert_eq!(tank.write().unwrap().fill(1, 10_000).unwrap(), 10_000);
    s.set(TANK, 0, CoverWant::Signal("stock"));
    // 新贴的件当场取样：10000 × 15 ÷ 12000 = 12.5。
    assert_eq!(s.state.industry.signal_at(TANK), 12);
}

#[test]
fn a_switch_stops_the_machine_and_keeps_its_progress() {
    // 不停机跑一遍，记下第一批完成的时刻。
    let mut free = Site::open();
    free.load_ore(8);
    let mut first = 0;
    while free.dust() == 0 {
        free.run(50, 50);
        first += 50;
        assert!(first < 600_000, "粉碎机没有开工");
    }

    let mut s = Site::open();
    s.load_ore(8);
    let half = first / 2 / 50 * 50;
    s.run(50, half);
    let before = s.progress();
    assert!(!before.is_empty());
    s.set(CRUSHER, 2, CoverWant::Switch(1));
    assert_eq!(s.status(), Status::Idle(Block::Switched));
    s.run(50, 60_000);
    assert_eq!((s.progress(), s.dust()), (before, 0));
    s.off(CRUSHER, 2);
    // 停了多久就晚多久：剩下的时间和不停机时一样。
    s.run(50, first - half - 50);
    assert_eq!(s.dust(), 0);
    s.run(50, 50);
    assert!(s.dust() > 0);
}

#[test]
fn a_switch_holds_on_the_scheduled_path_too() {
    // 单机走带线程池的推进入口，停机结果要和逐步推进一致。
    let pool = mw_runtime::SimPool::new(4).unwrap();
    let mut s = Site::open();
    s.load_ore(8);
    let go = |s: &mut Site, total: u64| {
        for _ in 0..total / 50 {
            s.state.advance_scheduled(50, Some(&pool), |_| {}).unwrap();
            s.feed();
        }
    };
    go(&mut s, 500);
    let before = s.progress();
    assert!(!before.is_empty());
    s.set(CRUSHER, 2, CoverWant::Switch(1));
    go(&mut s, 30_000);
    assert_eq!((s.progress(), s.dust()), (before.clone(), 0));
    s.off(CRUSHER, 2);
    go(&mut s, 500);
    assert!(s.dust() > 0 || s.progress() != before);
}

#[test]
fn a_switch_also_holds_the_covers_on_its_block_until_the_signal_is_strong_enough() {
    let mut s = Site::open();
    s.fill_chest(18);
    s.set(CHEST, 2, CoverWant::Signal("stock"));
    s.set(CHEST, 3, CoverWant::Switch(8));
    // 面 1 朝 -x，正对粉碎机。
    let push = CoverWant::Push {
        pull: false,
        tier: 0,
        keys: vec![],
    };
    s.set(CHEST, 1, push);
    let count = |s: &mut Site| {
        let chest = s.chests.chest_at(&s.world, CHEST).unwrap();
        let n = chest.read().unwrap().total();
        n
    };
    s.run(250, 1_000);
    assert_eq!(count(&mut s), 18);
    // 1,000 × 15 ÷ 1,728 = 8.6，够 8；推送件一拍一件，两拍后少 2 件。
    s.fill_chest(1_000 - 18);
    s.run(250, 500);
    assert_eq!(count(&mut s), 998);
}

#[test]
fn signal_and_switch_survive_a_save_with_the_same_level() {
    let mut s = Site::open();
    s.fill_chest(864);
    s.set(CHEST, 2, CoverWant::Signal("stock"));
    s.set(CHEST, 3, CoverWant::Switch(9));
    let mut store = Mem::default();
    s.state.industry.save_transit(&mut store).unwrap();
    let mut fresh = Site::open();
    fresh.state.industry.load_transit(&mut store).unwrap();
    // 箱子里还是空的，读回来的强度要等下一拍才会变。
    fresh.feed();
    assert_eq!(fresh.state.industry.signal_at(CHEST), 7);
    assert_eq!(
        fresh.state.industry.config_of(CHEST)[1..],
        s.state.industry.config_of(CHEST)[1..]
    );
}
