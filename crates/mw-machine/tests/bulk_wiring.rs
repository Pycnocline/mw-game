//! 一次登记整批事件与逐条登记、逐条全量接线对照；光伏逐秒推进与分页推进对照。
mod common;

use common::{stamp, ReversePages, ORE};
use mw_machine::*;
use mw_power::*;
use mw_world::{coord, BlockId, BlockPos, Chunk, ChunkPos, World, WorldEvent, AIR};

const WIRE: BlockId = BlockId(1);
const HEAVY: BlockId = BlockId(2);
const PRESS: BlockId = BlockId(3);
const PANEL: BlockId = BlockId(4);
const BANK: BlockId = BlockId(5);

struct Rng(u64);

impl Rng {
    fn below(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) % n
    }
}

fn factory() -> Factory {
    let mut f = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    for (id, capacity) in [(WIRE, 60), (HEAVY, 240)] {
        f.cables.register(
            id,
            CableKind {
                rated_tier: 2,
                capacity,
            },
        );
    }
    f.machines.register(
        PRESS,
        MachineKind {
            tier: 1,
            slots: 1,
            width: 4,
            input_cap: 5_000,
            output_cap: 5_000,
            tanks_in: vec![],
            tanks_out: vec![],
        },
    );
    f.power.register_generator(
        PANEL,
        GeneratorKind {
            tier: 1,
            width: 1,
            max_output: 24,
            priority: 1,
            fuel: None,
            free: Some(FreeModel::Sun),
        },
    );
    f.power.register_storage(
        BANK,
        StorageKind {
            tier: 1,
            width: 1,
            capacity: 40_000,
            leak: 0,
            charge: ChargeMode::Any,
            priority: 2,
        },
    );
    f
}

fn stock(f: &mut Factory) {
    for pos in f.machines.positions() {
        let mut m = f.plant.machine_mut(f.machines.machine_at(pos).unwrap());
        if m.input.count(ORE) == 0 {
            m.input.insert(ORE, 3_000);
            m.set_order(stamp(), 3_000, 0).unwrap();
        }
    }
}

fn same(a: &Factory, b: &Factory) {
    let (x, y) = (a.plant.grid(), b.plant.grid());
    assert_eq!(x.spec().nodes, y.spec().nodes);
    assert_eq!(x.spec().links, y.spec().links);
    assert_eq!(x.spec().sources, y.spec().sources);
    assert_eq!(x.spec().stores, y.spec().stores);
    assert_eq!(x.topology().segment_of, y.topology().segment_of);
    assert_eq!(x.topology().segment_tier, y.topology().segment_tier);
    assert_eq!(x.topology().source_status, y.topology().source_status);
    assert_eq!(x.topology().store_status, y.topology().store_status);
    assert_eq!(a.plant.flows(), b.plant.flows());
    assert_eq!(a.power.energy_levels(x), b.power.energy_levels(y));
    assert_eq!(a.machines.positions(), b.machines.positions());
    for pos in a.machines.positions() {
        let id = a.machines.machine_at(pos).unwrap();
        assert_eq!(b.machines.machine_at(pos), Some(id));
        assert_eq!(a.plant.machine_state(id), b.plant.machine_state(id));
    }
}

#[test]
fn batches_match_single_events_with_a_full_rewire_each() {
    for seed in 1..=6u64 {
        let mut rng = Rng(seed.wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let mut world = World::new();
        for x in -1..=0 {
            world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::default());
        }
        world.drain_events();
        let (mut batch, mut single) = (factory(), factory());
        let palette = [AIR, WIRE, WIRE, WIRE, HEAVY, PRESS, PANEL, BANK];
        for step in 1..=25 {
            for _ in 0..1 + rng.below(30) {
                let pos = BlockPos::new(
                    coord(rng.below(8) as i32 - 4),
                    coord(2 + rng.below(3) as i32),
                    coord(rng.below(6) as i32),
                );
                world.set_block(pos, palette[rng.below(8) as usize]);
            }
            let events = world.drain_events();
            batch.rebuild_cables();
            batch.on_events(&world, &events);
            for e in &events {
                single.rebuild_cables();
                single.on_events(&world, std::slice::from_ref(e));
            }
            // 逐条登记时世界已是批末状态，遮挡以最终地形为准。
            stock(&mut batch);
            stock(&mut single);
            let now = 60_000 + step * 1_700;
            batch.tick_to(now).unwrap();
            single.tick_to(now).unwrap();
            same(&batch, &single);
        }
    }
}

fn row(world: &mut World, bank: bool) -> Factory {
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::default());
    world.drain_events();
    for x in 0..10 {
        world.set_block(BlockPos::new(x, 4, 4), WIRE);
    }
    world.set_block(BlockPos::new(0, 5, 4), PANEL);
    for x in [3, 6] {
        world.set_block(BlockPos::new(x, 3, 4), PRESS);
    }
    if bank {
        world.set_block(BlockPos::new(9, 3, 4), BANK);
    }
    let mut f = factory();
    let events = world.drain_events();
    f.on_events(world, &events);
    f
}

#[test]
fn constant_sunlight_keeps_the_settled_grant_and_every_change_revokes_it() {
    let mut world = World::new();
    let mut paged = row(&mut world, false);
    let mut events = row(&mut World::new(), false);
    for f in [&mut paged, &mut events] {
        stock(f);
    }
    let mut kept = 0;
    // 跨过日出、正午、日落、入夜，每秒都和逐事件推进逐项比较。
    let spans = [100_000..130_000, 598_000..604_000, 718_000..724_000];
    for now in spans.into_iter().flat_map(|s| s.step_by(500)) {
        let before: *const Allocation = paged.plant.flows();
        paged.tick_parallel(now, &ReversePages, 1).unwrap();
        events.tick_to(now).unwrap();
        same(&paged, &events);
        let noon = (123_000..130_000).contains(&now);
        if noon && now % 1_000 == 0 && std::ptr::eq(before, paged.plant.flows()) {
            kept += 1;
        }
    }
    assert!(kept > 0, "正午供电不变，跨秒应沿用同一份授权");
}

#[test]
fn an_idle_plant_reuses_its_decision_until_the_battery_or_the_sun_changes() {
    let mut world = World::new();
    let mut f = row(&mut world, true);
    // 正午无用电，40,000 毫单位的电池由 24 单位每秒充满：1,666 毫秒后只剩零头。
    f.tick_to(300_000).unwrap();
    f.tick_to(301_000).unwrap();
    let store = f.power.store_at(BlockPos::new(9, 3, 4)).unwrap();
    assert_eq!(f.plant.grid().stored(store), 40_000);
    let full: *const Allocation = f.plant.flows();
    f.tick_to(310_000).unwrap();
    assert!(std::ptr::eq(full, f.plant.flows()));
    assert_eq!(f.plant.flows().store_in, [0]);

    f.plant.grid_mut().set_stored(store, 1_000);
    f.tick_to(311_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 25_000);
    // 遮住天空后立即停充。
    let events = [WorldEvent::BlockChanged {
        pos: BlockPos::new(0, 9, 4),
        old: AIR,
        new: HEAVY,
    }];
    f.on_events(&world, &events);
    f.tick_to(320_000).unwrap();
    assert_eq!(f.plant.grid().stored(store), 25_000);
    assert_eq!(f.plant.flows().source_out, [0]);
}
