//! 机器面件：贴在粉碎机一个面上的推送件，和相邻箱子之间按 250 毫秒一拍搬运。
//! 预期值手算：级别 0 每秒 4 件，即每拍 1 件；级别 1 每秒 8 件，即每拍 2 件。
//! 箱子 12 铜矿加 6 煤，白名单只放铜矿时 2 秒内最多搬走 8 铜矿，煤不动。

use mw_factory_host::FactoryState;
use mw_logistics::store::ItemStore;
use mw_logistics::Stack;
use mw_mod_factory::{cover_item, cover_off_item};
use mw_mod_logistics::site::Containers;
use mw_save::{SaveError, StateStore};
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

const CRUSHER: BlockPos = BlockPos::new(2, 4, 8);
const CHEST: BlockPos = BlockPos::new(3, 4, 8);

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

struct Site {
    reg: Registry,
    world: World,
    state: FactoryState,
    chests: Containers,
}

impl Site {
    fn open() -> Self {
        let reg = registry();
        let (items, recipes) = mw_content::default_items().unwrap();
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
        for (p, name) in [(CRUSHER, "crusher"), (CHEST, "chest")] {
            let id = s.reg.lookup(&format!("base:{name}")).unwrap();
            s.world.set_block(p, id);
        }
        s.feed();
        let ore = s.id("copper_ore");
        let coal = s.id("coal");
        let chest = s.chests.chest_at(&s.world, CHEST).unwrap();
        let mut c = chest.write().unwrap();
        assert_eq!(
            c.give(Stack {
                item: ore,
                count: 12
            }),
            12
        );
        assert_eq!(
            c.give(Stack {
                item: coal,
                count: 6
            }),
            6
        );
        drop(c);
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

    fn run(&mut self, steps: &[u64], total_ms: u64) {
        let (mut done, mut i) = (0, 0);
        while done < total_ms {
            let dt = steps[i % steps.len()].min(total_ms - done);
            self.state.advance(dt).unwrap();
            self.feed();
            done += dt;
            i += 1;
        }
    }

    /// 粉碎机输入里的铜矿与煤，箱子里的铜矿与煤。
    fn counts(&mut self) -> [u32; 4] {
        let (ore, coal) = (self.id("copper_ore"), self.id("coal"));
        let (a, b) = self
            .state
            .industry
            .with_machine(CRUSHER, |m| (m.input.count(ore), m.input.count(coal)))
            .unwrap();
        let chest = self.chests.chest_at(&self.world, CHEST).unwrap();
        let c = chest.read().unwrap();
        [a, b, c.count_of(ore), c.count_of(coal)]
    }
}

#[test]
fn a_pull_cover_feeds_the_machine_one_item_per_tick_and_obeys_its_whitelist() {
    let mut s = Site::open();
    // 面 0 朝 +x，正对箱子。
    let spec = cover_item(0, true, 0, &["copper_ore"]);
    assert!(s.state.industry.configurable(CRUSHER, &spec));
    s.state.industry.configure(CRUSHER, &spec).unwrap();
    s.feed();
    s.run(&[1000], 1000);
    assert_eq!(s.counts(), [4, 0, 8, 6]);
    s.run(&[1000], 1000);
    assert_eq!(s.counts(), [8, 0, 4, 6]);
}

#[test]
fn cover_progress_does_not_depend_on_how_time_is_sliced() {
    let spec = cover_item(0, true, 1, &["copper_ore"]);
    let mut seen = Vec::new();
    for steps in [&[2000][..], &[250], &[333, 97, 1000], &[1]] {
        let mut s = Site::open();
        s.state.industry.configure(CRUSHER, &spec).unwrap();
        s.feed();
        s.run(steps, 1500);
        seen.push(s.counts());
    }
    // 级别 1 每拍 2 件，1500 毫秒 6 拍，共 12 件，正好搬空箱里的铜矿。
    assert!(seen.iter().all(|c| *c == [12, 0, 0, 6]), "{seen:?}");
}

#[test]
fn removing_the_cover_stops_it_and_a_bad_setting_is_refused() {
    let mut s = Site::open();
    s.state
        .industry
        .configure(CRUSHER, &cover_item(0, true, 0, &[]))
        .unwrap();
    s.feed();
    s.run(&[250], 500);
    assert_eq!(s.counts()[0] + s.counts()[1], 2);
    s.state
        .industry
        .configure(CRUSHER, &cover_off_item(0))
        .unwrap();
    // 设置在下一次喂事件时生效，和管线一样。
    s.feed();
    s.run(&[250], 1000);
    assert_eq!(s.counts()[0] + s.counts()[1], 2);
    assert!(!s
        .state
        .industry
        .configurable(CRUSHER, &cover_item(6, true, 0, &[])));
    assert!(!s
        .state
        .industry
        .configurable(CRUSHER, &cover_item(0, true, 4, &[])));
}

#[test]
fn covers_survive_a_save_and_come_back_working() {
    let mut s = Site::open();
    let spec = cover_item(0, true, 0, &["copper_ore"]);
    s.state.industry.configure(CRUSHER, &spec).unwrap();
    let mut store = Mem::default();
    s.state.industry.save_transit(&mut store).unwrap();
    let mut fresh = Site::open();
    fresh.state.industry.load_transit(&mut store).unwrap();
    assert_eq!(fresh.state.industry.config_of(CRUSHER).last(), Some(&spec));
    fresh.feed();
    fresh.run(&[250], 1000);
    assert_eq!(fresh.counts(), [4, 0, 8, 6]);
}

#[test]
fn an_exact_meter_moves_the_set_count_once_a_second() {
    // 定量件每秒一次，每次正好 3 件：2 秒两次，箱里 12 变 6，粉碎机得 6。
    for steps in [&[1000][..], &[250], &[7, 993, 500]] {
        let mut s = Site::open();
        let spec = mw_mod_factory::cover_meter_item(0, true, "exact", 3, "copper_ore");
        assert!(s.state.industry.configurable(CRUSHER, &spec));
        s.state.industry.configure(CRUSHER, &spec).unwrap();
        s.feed();
        s.run(steps, 2000);
        assert_eq!(s.counts(), [6, 0, 6, 6], "{steps:?}");
    }
}

#[test]
fn a_keep_meter_on_the_chest_drains_only_what_is_above_the_floor() {
    // 箱子保留 8 件铜矿，向粉碎机推：第一次搬 4 件，之后箱里只剩 8，不再动。
    let mut s = Site::open();
    let spec = mw_mod_factory::cover_meter_item(1, false, "keep", 8, "copper_ore");
    s.state.industry.configure(CHEST, &spec).unwrap();
    s.feed();
    s.run(&[1000], 3000);
    assert_eq!(s.counts(), [4, 0, 8, 6]);
}

#[test]
fn meters_reject_bad_numbers_and_survive_a_save() {
    let mut s = Site::open();
    let bad = mw_mod_factory::cover_meter_item(0, true, "exact", 17, "copper_ore");
    assert!(!s.state.industry.configurable(CRUSHER, &bad));
    let zero = mw_mod_factory::cover_meter_item(0, true, "topup", 0, "copper_ore");
    assert!(!s.state.industry.configurable(CRUSHER, &zero));
    let spec = mw_mod_factory::cover_meter_item(0, true, "exact", 3, "copper_ore");
    s.state.industry.configure(CRUSHER, &spec).unwrap();
    let mut store = Mem::default();
    s.state.industry.save_transit(&mut store).unwrap();
    let mut fresh = Site::open();
    fresh.state.industry.load_transit(&mut store).unwrap();
    assert_eq!(fresh.state.industry.config_of(CRUSHER).last(), Some(&spec));
}

/// 两个相邻的储罐：左罐装 10,000 毫升流体 1，右罐空。返回现场。
fn tank_pair() -> (Site, BlockPos, BlockPos) {
    let mut s = Site::open();
    let (a, b) = (BlockPos::new(2, 6, 8), BlockPos::new(3, 6, 8));
    let tank = s.reg.lookup("base:tank").unwrap();
    s.world.set_block(a, tank);
    s.world.set_block(b, tank);
    s.feed();
    let t = s.chests.tanks().tank_at(&s.world, a).unwrap();
    assert_eq!(t.write().unwrap().fill(1, 10_000).unwrap(), 10_000);
    (s, a, b)
}

fn amounts(s: &mut Site, a: BlockPos, b: BlockPos) -> [u32; 2] {
    let amt = |s: &mut Site, p| {
        let t = s.chests.tanks().tank_at(&s.world, p).unwrap();
        let n = t.read().unwrap().amount();
        n
    };
    [amt(s, a), amt(s, b)]
}

#[test]
fn a_pump_cover_moves_fluid_by_tier_and_not_by_step_size() {
    // 级别 0 每秒 1,000 毫升即每拍 250；级别 1 每拍 500，6 拍共 3,000。
    for (tier, total, want) in [(0, 2000, 2000), (1, 1500, 3000)] {
        for steps in [&[1500][..], &[250], &[123, 877, 1]] {
            let (mut s, a, b) = tank_pair();
            let spec = mw_mod_factory::cover_pump_item(0, false, tier);
            assert!(s.state.industry.configurable(a, &spec));
            s.state.industry.configure(a, &spec).unwrap();
            s.feed();
            s.run(steps, total);
            assert_eq!(
                amounts(&mut s, a, b),
                [10_000 - want, want],
                "{tier} {steps:?}"
            );
        }
    }
}

#[test]
fn a_pull_pump_on_the_empty_tank_drains_the_full_one_and_survives_a_save() {
    let (mut s, a, b) = tank_pair();
    let spec = mw_mod_factory::cover_pump_item(1, true, 0);
    s.state.industry.configure(b, &spec).unwrap();
    let mut store = Mem::default();
    s.state.industry.save_transit(&mut store).unwrap();
    s.feed();
    s.run(&[500], 1000);
    assert_eq!(amounts(&mut s, a, b), [9_000, 1_000]);
    let (mut fresh, _, _) = tank_pair();
    fresh.state.industry.load_transit(&mut store).unwrap();
    assert_eq!(fresh.state.industry.config_of(b).last(), Some(&spec));
}
