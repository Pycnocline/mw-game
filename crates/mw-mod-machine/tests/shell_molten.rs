//! 熔化机与铸造机端到端：放下、接二档光伏与电缆，熔化与铸造按暂定表产出。
//! 期望值由规则独立推导（一份锭 = 4 个四分之一份，每份 25 毫升，即 100 毫升熔融流体）：
//! 板 4 份 = 100 毫升，杆 2 份 = 50 毫升，齿轮 12 份 = 300 毫升；熔化再铸造不增不减。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

fn place(device: &str) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 二档光伏 24 单位，设备要 40：并联两块。
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), "base:solar_panel_t2"),
        (BlockPos::new(1, 1, 1), "base:cable_t2"),
        (BlockPos::new(2, 1, 1), device),
        (BlockPos::new(1, 1, 2), "base:solar_panel_t2"),
    ] {
        world.set_block(pos, reg.lookup(name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

fn tank(shop: &Workshop, spot: BlockPos) -> Option<(String, u32)> {
    let c = shop
        .read_machine(spot, |m| m.tanks_out[0].read().unwrap().contents())
        .unwrap();
    c.map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a))
}

#[test]
fn a_melter_turns_an_ingot_into_a_hundred_millilitres() {
    let (mut shop, spot) = place("base:melter_t2");
    let ingot = shop.items().id("ingot_tin").unwrap().0;
    shop.with_machine(spot, |m| ItemIo::insert(m, ingot, 2))
        .unwrap();
    shop.advance(10_000).unwrap();
    assert_eq!(tank(&shop, spot), Some(("molten_tin".into(), 200)));
}

fn cast(molten: &str, ml: u32, out: &str, pick: bool) -> u32 {
    let (mut shop, spot) = place("base:caster_t2");
    let fluid = shop.fluid_id(molten).unwrap();
    let item = shop.items().id(out).unwrap().0;
    if pick {
        // 同一种熔融流体能铸多种形态，默认铸锭；其余形态由玩家选配方。
        let want = shop
            .recipes_at(spot)
            .into_iter()
            .find(|r| {
                r.outputs.first().is_some_and(|o| o.0 == item) && r.fluids.inputs[0].0 == fluid
            })
            .expect("该形态有配方")
            .id;
        shop.set_recipe_choice(spot, Some(want)).unwrap();
    }
    shop.with_machine(spot, |m| {
        m.tanks_in[0].write().unwrap().fill(fluid, ml).unwrap();
    })
    .unwrap();
    shop.advance(10_000).unwrap();
    shop.read_machine(spot, |m| m.output.count(item)).unwrap()
}

#[test]
fn a_caster_casts_ingots_by_default_and_other_forms_when_picked() {
    assert_eq!(cast("molten_bronze", 100, "ingot_bronze", false), 1);
    assert_eq!(cast("molten_bronze", 100, "plate_bronze", true), 1);
    assert_eq!(cast("molten_bronze", 300, "gear_bronze", true), 1);
    assert_eq!(cast("molten_bronze", 100, "rod_bronze", true), 2);
}
