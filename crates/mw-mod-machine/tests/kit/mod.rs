//! 本目录各集成测试共用的辅助函数。每个测试只用其中几项。
#![allow(dead_code, unused_imports)]

use mw_content::shard_blocks::register_shell_blocks;
use mw_machine::register_machine_blocks;
use mw_machine::ItemIo;
use mw_mod_machine::AllocStrategy;
use mw_mod_machine::MachineModule;
use mw_mod_machine::MachineSnapshot;
use mw_mod_machine::RecipeSpec;
use mw_mod_machine::Workshop;
use mw_mod_machine::MACHINE_ID;
use mw_power::PowerSnapshot;
use mw_runtime::Context;
use mw_runtime::MemoryStore;
use mw_runtime::Module;
use mw_runtime::ModuleSet;
use mw_runtime::RawCmd;
use mw_runtime::Stage;
use mw_runtime::System;
use mw_runtime::Wake;
use mw_runtime::WorldConfig;
use mw_structure::StructureChanged;
use mw_world::BlockPos;
use mw_world::BlockRegistry;
use mw_world::Chunk;
use mw_world::Registry;
use mw_world::World;
use mw_world::AIR;

/// 共用辅助：`fill`。
pub fn fill(shop: &mut Workshop, spot: BlockPos, tank: usize, fluid: &str, ml: u32) {
    let id = shop.fluid_id(fluid).unwrap();
    shop.with_machine(spot, |m| {
        m.tanks_in[tank].write().unwrap().fill(id, ml).unwrap();
    })
    .unwrap();
}

/// 共用辅助：`out_tank`。
pub fn out_tank(shop: &Workshop, spot: BlockPos, i: usize) -> Option<(String, u32)> {
    let c = shop
        .read_machine(spot, |m| m.tanks_out[i].read().unwrap().contents())
        .unwrap();
    c.map(|(f, a)| (shop.fluid_key(f).unwrap().to_owned(), a))
}

/// 共用辅助：`place`。
pub fn place(device: &str) -> (Workshop, BlockPos) {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    let mut shop = Workshop::new(&reg).unwrap();
    shop.advance(200_000).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    // 电网档位取首个终端的档位，机器要与电源同档；游戏里光伏最高三档，所以四档只在内容测试里核对映射。
    // 二档光伏只有 24 单位，离心机与空分机要 40：再接一块并联，共 48。
    let tier = device.rsplit('t').next().unwrap();
    for (pos, name) in [
        (BlockPos::new(0, 1, 1), format!("base:solar_panel_t{tier}")),
        (BlockPos::new(1, 1, 1), format!("base:cable_t{tier}")),
        (BlockPos::new(2, 1, 1), device.to_owned()),
        (BlockPos::new(1, 1, 2), format!("base:solar_panel_t{tier}")),
    ] {
        world.set_block(pos, reg.lookup(&name).unwrap());
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    let spot = BlockPos::new(2, 1, 1);
    assert!(shop.is_machine(spot), "{device} 放下后应登记为机器");
    (shop, spot)
}

/// 共用辅助：`cmd`。
pub fn cmd(target: &str, op: u64, rev: u64, payload: &str) -> RawCmd {
    RawCmd {
        target: target.into(),
        player: 1,
        op,
        expected_revision: rev,
        payload: payload.as_bytes().to_vec(),
    }
}
