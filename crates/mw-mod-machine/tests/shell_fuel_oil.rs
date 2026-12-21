//! 燃料油改质与燃烧：化工控制器把重油与氢改成燃料油，气体发电机能烧它。
//! 期望值由规则独立推导（数值暂定）：900 毫升重油加 100 毫升氢得 1000 毫升燃料油，体积守恒；
//! 燃料油的热值是轻气的 2 倍（3600 对 1800），发电机从罐里按需补进燃料缓冲，罐会被抽走一部分。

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
fn a_chem_controller_reforms_heavy_oil_and_hydrogen_into_fuel_oil() {
    let (mut shop, spot) = place("base:chem_controller_t3");
    // 重油加氢的料也够裂解配方，自动选会先做裂解；改质要手动选配方。
    let fuel_oil = shop.fluid_id("fuel_oil").unwrap();
    let reform = shop
        .recipes_at(spot)
        .into_iter()
        .find(|r| r.fluids.outputs.iter().any(|o| o.0 == fuel_oil))
        .expect("化工控制器应有改质配方")
        .id;
    shop.set_recipe_choice(spot, Some(reform)).unwrap();
    fill(&mut shop, spot, 0, "heavy_oil", 900);
    fill(&mut shop, spot, 1, "hydrogen", 100);
    shop.advance(7_000).unwrap();
    assert_eq!(out_tank(&shop, spot, 0), Some(("fuel_oil".into(), 1000)));
}

#[test]
fn a_gas_generator_draws_fuel_oil_from_its_tank() {
    let (mut shop, spot) = place("base:gas_generator_t1");
    fill(&mut shop, spot, 0, "fuel_oil", 1000);
    shop.advance(5_000).unwrap();
    let left = shop
        .read_machine(spot, |m| m.tanks_in[0].read().unwrap().contents())
        .unwrap()
        .map_or(0, |c| c.1);
    assert!(left < 1000, "发电机应从罐里抽走燃料油，剩 {left}");
}
