//! 真正的工场线程池，跨页补料、变更配方，按完整存档域核对串行事件驱动结果。
use mw_machine::{register_machine_blocks, ItemIo, MACHINES_DOMAIN, POWER_DOMAIN};
use mw_mod_machine::Workshop;
use mw_runtime::{MemoryStore, SimPool, StateStore};
use mw_world::{coord, BlockPos, BlockRegistry, Chunk, Registry, World, AIR, CHUNK_SIZE};

const COUNT: i32 = 521;
fn at(row: i32, offset: i32) -> BlockPos {
    BlockPos::new(coord(row * 4 + offset), 32, 0)
}

fn workshop() -> Workshop {
    let mut blocks = Registry::new();
    register_machine_blocks(&mut blocks).unwrap();
    let mut shop = Workshop::new(&blocks).unwrap();
    let mut world = World::new();
    for row in 0..COUNT {
        if (row * 4) % CHUNK_SIZE == 0 {
            world.insert_chunk(at(row, 0).chunk(), Chunk::filled(AIR));
        }
        for (x, key) in ["base:generator", "base:cable", "base:crusher"]
            .into_iter()
            .enumerate()
        {
            world.set_block(at(row, x as i32), blocks.lookup(key).unwrap());
        }
    }
    let events = world.drain_events();
    let coal = shop.items().id("coal").unwrap().0;
    let f = &mut shop.factory;
    f.on_events(&world, &events);
    for row in 0..COUNT {
        assert_eq!(
            f.power.insert_fuel(f.plant.grid_mut(), at(row, 0), coal, 1),
            1
        );
    }
    shop
}

fn run(threads: usize) -> Vec<Vec<u8>> {
    let pool = (threads > 1).then(|| SimPool::new(threads).unwrap());
    let mut shop = workshop();
    let mut trace = Vec::new();
    for (key, parity, duration) in [
        ("copper_ore", 0, 3999),
        ("iron_ore", 1, 1),
        ("copper_ore", 1, 9060),
    ] {
        let item = shop.items().id(key).unwrap().0;
        for row in (parity..COUNT).step_by(2) {
            assert_eq!(
                shop.with_machine(at(row, 2), |m| m.insert(item, 2)),
                Some(2)
            );
        }
        if threads == 0 {
            shop.advance(duration).unwrap();
        } else {
            let mut left = duration;
            while left > 0 {
                let dt = left.min(1513);
                shop.advance_scheduled(dt, pool.as_ref(), |_| {}).unwrap();
                left -= dt;
            }
        }
        let mut store = MemoryStore::default();
        assert!(shop.save_blocks(&mut store).is_empty());
        for domain in [MACHINES_DOMAIN, POWER_DOMAIN] {
            trace.push(store.read_state(domain).unwrap().unwrap());
        }
    }
    assert!(shop
        .read_machine(at(519, 2), |m| m.capture().energy_used > 0)
        .unwrap());
    trace
}

#[test]
fn serial_and_workers_produce_identical_machine_and_grid_domains() {
    let reference = run(0);
    for n in [1, 2, 4, 8] {
        for (step, bytes) in run(n).iter().enumerate() {
            assert!(reference[step] == *bytes, "threads={n}, step={step}");
        }
    }
}
