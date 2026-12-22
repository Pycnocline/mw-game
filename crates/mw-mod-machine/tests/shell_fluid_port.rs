//! 流体口：入口口（冶炼蓝图认得七档）与出料口（厂房用）每档都是一只带罐的口机器，罐容随档位按 2000 毫升递增。

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::register_machine_blocks;
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

#[test]
fn every_fluid_port_tier_is_a_tank_port_of_growing_size() {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let blueprint = mw_structure::smelter_blueprint::smelter_blueprint_json();
    for t in 1..=7u32 {
        let name = format!("base:port_fluid_in_t{t}");
        assert!(blueprint.contains(&name), "{name} 应在冶炼蓝图里");
        let mut shop = Workshop::new(&reg).unwrap();
        let mut world = World::new();
        let spot = BlockPos::new(2, 1, 1);
        world.insert_chunk(spot.chunk(), Chunk::filled(AIR));
        world.drain_events();
        world.set_block(spot, reg.lookup(&name).unwrap());
        let events = world.drain_events();
        shop.factory.on_events(&world, &events);
        let cap = shop
            .read_machine(spot, |m| m.tanks_in[0].read().unwrap().capacity())
            .unwrap();
        assert_eq!(cap, 2000 * t);
        let outlet = reg.lookup(&format!("base:port_fluid_out_t{t}")).unwrap();
        world.set_block(spot, outlet);
        let events = world.drain_events();
        shop.factory.on_events(&world, &events);
        let sizes = shop.read_machine(spot, |m| {
            let cap = m.tanks_out[0].read().unwrap().capacity();
            (m.tanks_in.len(), cap)
        });
        assert_eq!(sizes, Some((0, 2000 * t)));
    }
}
