//! 同一工场改变观察频率或中途加载，不应改变完工、在制、库存和耗能。
use mw_machine::{register_machine_blocks, ItemIo, Machine, MachineState};
use mw_mod_machine::Workshop;
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn at(x: i32) -> BlockPos {
    BlockPos::new(x, 0, 0)
}

fn setup(device: &str, saved: Option<(u64, &mut MemoryStore)>) -> (Workshop, World) {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    if let Some((time, store)) = saved {
        // 方块域只存生产与电力。宿主单独给出恢复时刻。
        shop.advance(&world, time).unwrap();
        assert!(shop.load_blocks(store).is_empty());
    }
    for (x, name) in [(0, "base:generator"), (1, "base:cable"), (2, device)] {
        world.set_block(at(x), blocks.lookup(name).unwrap());
    }
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    (shop, world)
}

fn factory(device: &str) -> (Workshop, World) {
    let (mut shop, world) = setup(device, None);
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), at(0), coal, 1), 1);
    (shop, world)
}

fn feed(shop: &mut Workshop, item: &str, count: u32) {
    let id = shop.items().id(item).unwrap().0;
    assert_eq!(
        shop.with_machine(at(2), |m| m.insert(id, count)),
        Some(count)
    );
}

fn snapshot(shop: &Workshop) -> (u64, MachineState, u64) {
    let f = &shop.factory;
    let fuel = f.plant.grid().fuel(f.power.source_at(at(0)).unwrap());
    (
        shop.now_ms(),
        shop.read_machine(at(2), Machine::capture).unwrap(),
        fuel,
    )
}

#[test]
fn multiple_recipes_and_reload_keep_exact_progress_and_fuel() {
    let run = |steps: &[u64], reload: Option<usize>| {
        let (mut shop, mut world) = factory("base:crusher");
        feed(&mut shop, "copper_ore", 2);
        feed(&mut shop, "iron_ore", 4);
        for (i, &ms) in steps.iter().enumerate() {
            shop.advance(&world, ms).unwrap();
            if reload == Some(i) {
                let mut store = MemoryStore::default();
                assert!(shop.save_blocks(&mut store).is_empty());
                let before = snapshot(&shop);
                (shop, world) = setup("base:crusher", Some((shop.now_ms(), &mut store)));
                assert_eq!(before, snapshot(&shop));
            }
        }
        snapshot(&shop)
    };
    let one = run(&[14_000], None);
    assert_eq!(one.0, 14_000);
    assert_eq!(one.1.next_seq, 3);
    assert!(one.1.batches.is_empty());
    assert_eq!(one.1.output.iter().map(|s| s.count).sum::<u32>(), 9);
    assert_eq!(one.1.energy_used, 280_000);
    assert_eq!(one.2, 320_000);
    let slices = [0, 3_999, 1, 0, 2_411, 2_589, 5_000];
    for cut in [None, Some(1), Some(2), Some(4)] {
        assert_eq!(run(&slices, cut), one);
    }
    let boundary = run(&[4_000], None);
    assert_eq!(boundary.1.next_seq, 2);
    assert_eq!(boundary.1.batches[0].progress_ms, 0);
    assert_eq!(boundary, run(&[3_999, 1, 0, 0], None));
    assert_eq!(run(&[7_031], None), run(&[4_000, 3_031], Some(0)));
}

#[test]
fn pending_order_survives_power_loss_before_switching_back_to_stock() {
    let (mut shop, world) = setup("base:crusher", None);
    feed(&mut shop, "iron_ore", 2);
    shop.advance(&world, 0).unwrap();
    let waiting = snapshot(&shop).1;
    assert_eq!(waiting.order.as_ref().unwrap().remaining, 1);
    assert!(waiting.batches.is_empty());
    feed(&mut shop, "copper_ore", 2);
    shop.advance(&world, 31_000).unwrap();
    let stalled = snapshot(&shop).1;
    assert_eq!(stalled.order, waiting.order);
    assert_eq!(stalled.energy_used, 0);
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), at(0), coal, 1), 1);
    shop.advance(&world, 5_000).unwrap();
    let resumed = snapshot(&shop).1;
    assert_eq!(resumed.batches.len(), 1);
    assert_eq!(resumed.batches[0].progress_ms, 0);
    assert_eq!(resumed.batches[0].mode.duration_ms, 4_000);
    assert_eq!(resumed.energy_used, 100_000);
}

#[test]
fn no_input_recipe_stops_at_output_capacity_and_keeps_batch_cap() {
    let (mut shop, world) = factory("base:water_pump_t1");
    shop.advance(&world, 12_000).unwrap();
    let full = snapshot(&shop).1;
    assert_eq!(
        full.tanks_out,
        [Some((shop.fluid_id("water").unwrap(), 4_000))]
    );
    assert_eq!(full.order.as_ref().unwrap().remaining, 996);
    assert!(full.batches.is_empty());
    shop.advance(&world, 0).unwrap();
    assert_eq!(full, snapshot(&shop).1);
}
