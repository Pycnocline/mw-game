//! 同一工场改变观察频率或中途加载，不应改变完工、在制、库存和耗能。
use mw_machine::{register_machine_blocks, ItemIo, Machine, MachineState};
use mw_mod_machine::Workshop;
use mw_runtime::MemoryStore;
use mw_world::{
    coord, BlockDef, BlockPos, BlockRegistry, Chunk, Registry, World, WorldEvent, AIR, CHUNK_SIZE,
};

fn at(x: i32) -> BlockPos {
    // 电缆和发电机留在前一个区块，单独验证机器卸载后的查配方行为。
    BlockPos::new(coord(CHUNK_SIZE - 2 + x), 0, 0)
}

fn setup(device: &str, saved: Option<(u64, &mut MemoryStore)>) -> (Workshop, World) {
    let mut blocks = Registry::new();
    if saved.is_some() {
        // 读档时改变注册顺序，方块编号不能沿用旧局的值。
        blocks
            .register(BlockDef::solid("test:before_machines", 0))
            .unwrap();
    }
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let mut world = World::new();
    world.insert_chunk(at(0).chunk(), Chunk::filled(AIR));
    world.insert_chunk(at(2).chunk(), Chunk::filled(AIR));
    world.drain_events();
    if let Some((time, store)) = saved {
        // 方块域只存生产与电力。宿主单独给出恢复时刻。
        shop.advance(time).unwrap();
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
        let (mut shop, _) = factory("base:crusher");
        feed(&mut shop, "copper_ore", 2);
        feed(&mut shop, "iron_ore", 4);
        for (i, &ms) in steps.iter().enumerate() {
            shop.advance(ms).unwrap();
            if reload == Some(i) {
                let mut store = MemoryStore::default();
                assert!(shop.save_blocks(&mut store).is_empty());
                let before = snapshot(&shop);
                (shop, _) = setup("base:crusher", Some((shop.now_ms(), &mut store)));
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
    let (mut shop, _) = setup("base:crusher", None);
    feed(&mut shop, "iron_ore", 2);
    shop.advance(0).unwrap();
    let waiting = snapshot(&shop).1;
    assert_eq!(waiting.order.as_ref().unwrap().remaining, 1);
    assert!(waiting.batches.is_empty());
    feed(&mut shop, "copper_ore", 2);
    shop.advance(31_000).unwrap();
    let stalled = snapshot(&shop).1;
    assert_eq!(stalled.order, waiting.order);
    assert_eq!(stalled.energy_used, 0);
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    assert_eq!(f.power.insert_fuel(f.plant.grid_mut(), at(0), coal, 1), 1);
    shop.advance(5_000).unwrap();
    let resumed = snapshot(&shop).1;
    assert_eq!(resumed.batches.len(), 1);
    assert_eq!(resumed.batches[0].progress_ms, 0);
    assert_eq!(resumed.batches[0].mode.duration_ms, 4_000);
    assert_eq!(resumed.energy_used, 100_000);
}

#[test]
fn no_input_recipe_stops_at_output_capacity_and_keeps_batch_cap() {
    let (mut shop, _) = factory("base:water_pump_t1");
    shop.advance(12_000).unwrap();
    let full = snapshot(&shop).1;
    assert_eq!(
        full.tanks_out,
        [Some((shop.fluid_id("water").unwrap(), 4_000))]
    );
    assert_eq!(full.order.as_ref().unwrap().remaining, 996);
    assert!(full.batches.is_empty());
    shop.advance(0).unwrap();
    assert_eq!(full, snapshot(&shop).1);
}

#[test]
fn unloading_before_first_order_or_recipe_change_preserves_production() {
    let run = |leave: Option<u64>| {
        let (mut shop, mut world) = factory("base:crusher");
        feed(&mut shop, "copper_ore", 2);
        feed(&mut shop, "iron_ore", 2);
        if let Some(at_ms) = leave {
            if at_ms > 0 {
                shop.advance(at_ms).unwrap();
            }
            let id = shop.factory.machines.machine_at(at(2));
            let chunk = world.remove_chunk(at(2).chunk()).unwrap();
            let events = world.drain_events();
            assert!(shop.factory.on_events(&world, &events).is_empty());
            shop.advance(9_000 - at_ms).unwrap();
            let away = snapshot(&shop);
            world.insert_chunk(at(2).chunk(), chunk);
            let events = world.drain_events();
            assert!(shop.factory.on_events(&world, &events).is_empty());
            shop.advance(0).unwrap();
            assert_eq!(shop.factory.machines.machine_at(at(2)), id);
            assert_eq!(away, snapshot(&shop));
        } else {
            shop.advance(9_000).unwrap();
        }
        snapshot(&shop)
    };
    let loaded = run(None);
    assert_eq!(loaded.1.next_seq, 2);
    assert_eq!(loaded.2, 420_000);
    for leave in [0, 3_999, 4_000] {
        assert_eq!(run(Some(leave)), loaded);
    }
}

#[test]
fn replacing_and_removing_a_machine_rebinds_only_the_current_position() {
    let (mut shop, mut world) = factory("base:crusher");
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let press = blocks.lookup("base:press").unwrap();
    let ore = shop.items().id("copper_ore").unwrap().0;
    let gear = shop.items().id("gear").unwrap().0;
    feed(&mut shop, "copper_ore", 2);
    shop.advance(1_000).unwrap();
    world.set_block(at(2), press);
    let events = world.drain_events();
    let dropped = shop.factory.on_events(&world, &events);
    assert_eq!(dropped.len(), 1);
    assert_eq!(dropped[0].items, [(ore, 2)]);

    feed(&mut shop, "copper_ore", 2);
    feed(&mut shop, "iron_ingot", 2);
    let id = shop.factory.machines.machine_at(at(2));
    // 首次扫描和放置报告同一台机器时，库存及机器身份不变。
    let duplicate = WorldEvent::BlockChanged {
        pos: at(2),
        old: AIR,
        new: press,
    };
    assert!(shop.factory.on_events(&world, &[duplicate]).is_empty());
    assert_eq!(shop.factory.machines.machine_at(at(2)), id);
    shop.advance(2_000).unwrap();
    assert_eq!(shop.read_machine(at(2), |m| m.output.count(gear)), Some(1));
    assert_eq!(shop.read_machine(at(2), |m| m.input.count(ore)), Some(2));

    world.set_block(at(2), AIR);
    let events = world.drain_events();
    assert_eq!(shop.factory.on_events(&world, &events).len(), 1);
    assert!(!shop.is_machine(at(2)));
    shop.advance(8_000).unwrap();
    let f = &shop.factory;
    assert_eq!(
        f.plant.grid().fuel(f.power.source_at(at(0)).unwrap()),
        540_000
    );
}

#[test]
fn saved_orders_and_the_new_recipe_key_are_independent() {
    let (mut shop, _) = factory("base:crusher");
    feed(&mut shop, "copper_ore", 2);
    feed(&mut shop, "iron_ore", 2);
    shop.advance(123).unwrap();
    let before = shop
        .read_machine(at(2), Machine::recipe_block)
        .unwrap()
        .unwrap();
    let mut store = MemoryStore::default();
    assert!(shop.save_blocks(&mut store).is_empty());
    let (mut restored, _) = setup("base:crusher", Some((123, &mut store)));
    let after = restored
        .read_machine(at(2), Machine::recipe_block)
        .unwrap()
        .unwrap();
    assert_ne!(before, after);
    let mut roundtrip = MemoryStore::default();
    assert!(restored.save_blocks(&mut roundtrip).is_empty());
    assert_eq!(store, roundtrip);
    restored.advance(8_877).unwrap();
    shop.advance(8_877).unwrap();
    assert_eq!(snapshot(&restored), snapshot(&shop));
}
