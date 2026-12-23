//! 本目录各集成测试共用的辅助函数。每个测试只用其中几项。
#![allow(dead_code, unused_imports)]

use mw_factory_host::FactoryState;
use mw_factory_host::Industry;
use mw_save::ChunkStore;
use mw_save::DirStore;
use mw_world::BlockPos;
use mw_world::BlockRegistry;
use mw_world::Chunk;
use mw_world::ChunkPos;
use mw_world::Registry;
use mw_world::World;
use mw_world::WorldEvent;
use mw_world::AIR;

/// 共用辅助：`registry`。
pub fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    reg
}
