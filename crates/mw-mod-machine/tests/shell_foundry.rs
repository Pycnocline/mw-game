//! 铸造控制器端到端：同一座三档控制器按选定配方分别熔化、合金与铸造。
//! 期望值由规则独立推导：一份锭 = 100 毫升熔融流体；焊料 = 1 锡锭 + 1 铅锭 → 2 焊料锭；
//! 熔化再铸造不增不减。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

const SPOT: BlockPos = BlockPos::new(2, 1, 1);

fn place(device: &str) -> Workshop {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 三档光伏 96 单位，够一台三档设备。
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), "base:solar_panel_t3"),
        (BlockPos::new(1, 1, 1), "base:cable_t3"),
        (SPOT, device),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    assert!(shop.is_machine(SPOT), "{device} 放下后应登记为机器");
    shop
}

/// 选定产出 `out` 的配方（`fluid_in` 为真时要求配方耗熔融流体）。
fn pick(shop: &mut Workshop, out: &str, melt: bool) {
    let item = shop.items().id(out).map(|i| i.0);
    let want = shop
        .recipes_at(SPOT)
        .into_iter()
        .find(|r| {
            if melt {
                !r.fluids.outputs.is_empty()
                    && item.is_some_and(|i| r.inputs.iter().any(|x| x.0 == i))
            } else {
                item.is_some_and(|i| r.outputs.first().is_some_and(|o| o.0 == i))
            }
        })
        .expect("有该配方")
        .id;
    shop.set_recipe_choice(SPOT, Some(want)).unwrap();
}

/// 选定耗熔融流体、产出 `out` 的铸造配方（青铜锭另有合金配方，不能只按产物选）。
fn cast_pick(shop: &mut Workshop, out: &str) {
    let item = shop.items().id(out).unwrap().0;
    let want = shop
        .recipes_at(SPOT)
        .into_iter()
        .find(|r| !r.fluids.inputs.is_empty() && r.outputs.first().is_some_and(|o| o.0 == item))
        .expect("有该铸造配方")
        .id;
    shop.set_recipe_choice(SPOT, Some(want)).unwrap();
}

fn put(shop: &mut Workshop, key: &str, n: u32) {
    let id = shop.items().id(key).unwrap().0;
    shop.with_machine(SPOT, |m| ItemIo::insert(m, id, n))
        .unwrap();
}

#[test]
fn one_foundry_melts_alloys_and_casts() {
    // 熔化：2 锡锭 → 200 毫升熔融锡。
    let mut shop = place("base:foundry_controller_t3");
    pick(&mut shop, "ingot_tin", true);
    put(&mut shop, "ingot_tin", 2);
    shop.advance(20_000).unwrap();
    let out = shop
        .read_machine(SPOT, |m| m.tanks_out[0].read().unwrap().contents())
        .unwrap()
        .unwrap();
    assert_eq!((shop.fluid_key(out.0).unwrap(), out.1), ("molten_tin", 200));

    // 合金：1 锡 + 1 铅 → 2 焊料。
    let mut shop = place("base:foundry_controller_t3");
    pick(&mut shop, "ingot_solder", false);
    put(&mut shop, "ingot_tin", 1);
    put(&mut shop, "ingot_lead", 1);
    shop.advance(20_000).unwrap();
    let solder = shop.items().id("ingot_solder").unwrap().0;
    assert_eq!(
        shop.read_machine(SPOT, |m| m.output.count(solder)).unwrap(),
        2
    );

    // 铸造：100 毫升熔融青铜 → 1 青铜锭。
    let mut shop = place("base:foundry_controller_t3");
    cast_pick(&mut shop, "ingot_bronze");
    let fluid = shop.fluid_id("molten_bronze").unwrap();
    shop.with_machine(SPOT, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, 100).unwrap();
    })
    .unwrap();
    shop.advance(20_000).unwrap();
    let bronze = shop.items().id("ingot_bronze").unwrap().0;
    assert_eq!(
        shop.read_machine(SPOT, |m| m.output.count(bronze)).unwrap(),
        1
    );
}
