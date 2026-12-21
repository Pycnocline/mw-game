//! 燃料电池：氢和氧一起进罐，发电并产出水。数值暂定（待平衡）。
//! 期望值由规则独立推导：氢每毫升 1000 毫单位；每毫升氢要 0.5 毫升氧、出 0.5 毫升水。
//! 灌 1000 毫升氢、100 毫升氧：氧只够烧 100/0.5 = 200 毫升氢，故氢剩 800、氧耗尽、水得 100。
//! 没有氧就不烧，氢不动。
use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::register_machine_blocks;
use mw_mod_machine::Workshop;
use mw_runtime::MemoryStore;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const NOON_MS: u64 = 200_000;

/// 三档光伏、三档电缆、被测机器依次相邻。
fn place(device: &str) -> (Workshop, BlockPos) {
    build(device, None)
}

/// 同 [`place`]；给出存档时先把时钟推到存档时刻并读档，再放方块，读档前多登记一个方块以改变编号。
fn build(device: &str, saved: Option<(u64, &mut MemoryStore)>) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    if saved.is_some() {
        reg.register(mw_world::BlockDef::solid("test:before_machines", 0))
            .unwrap();
    }
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    match saved {
        Some((time, store)) => {
            shop.advance(time).unwrap();
            assert!(shop.load_blocks(store).is_empty());
        }
        None => shop.advance(NOON_MS).unwrap(),
    }
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    for (x, name) in [
        (0, "base:solar_panel_t3"),
        (1, "base:cable_t3"),
        (2, device),
    ] {
        world.set_block(BlockPos::new(x, 1, 1), reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

fn fill(shop: &mut Workshop, spot: BlockPos, tank: usize, fluid: &str, ml: u32) {
    let id = shop.fluid_id(fluid).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[tank].write().unwrap().fill(id, ml).unwrap();
    })
    .unwrap();
}

fn out_tank(shop: &Workshop, spot: BlockPos, i: usize) -> Option<(String, u32)> {
    let c = shop
        .read_machine(spot, |m| m.tanks_out[i].read().unwrap().contents())
        .unwrap();
    c.map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a))
}

#[test]
fn a_fuel_cell_burns_hydrogen_only_as_far_as_oxygen_lasts_and_makes_water() {
    let (mut shop, spot) = place("base:fuel_cell_controller_t3");
    fill(&mut shop, spot, 0, "hydrogen", 1000);
    fill(&mut shop, spot, 1, "oxygen", 100);
    shop.advance(5_000).unwrap();
    let tank = |i: usize| {
        shop.read_machine(spot, |m| m.tanks_in[i].read().unwrap().contents())
            .unwrap()
            .map_or(0, |c| c.1)
    };
    assert_eq!(tank(0), 800);
    assert_eq!(tank(1), 0);
    assert_eq!(out_tank(&shop, spot, 0), Some(("water".into(), 100)));
}

#[test]
fn a_fuel_cell_without_oxygen_leaves_the_hydrogen_alone() {
    let (mut shop, spot) = place("base:fuel_cell_controller_t3");
    fill(&mut shop, spot, 0, "hydrogen", 1000);
    shop.advance(5_000).unwrap();
    let left = shop
        .read_machine(spot, |m| m.tanks_in[0].read().unwrap().contents())
        .unwrap()
        .map_or(0, |c| c.1);
    assert_eq!(left, 1000);
    assert_eq!(out_tank(&shop, spot, 0), None);
}
