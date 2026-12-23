//! 熔星炉测试共用的方块表。

use mw_world::Registry;

pub fn registry() -> Registry {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    // 楼梯塔的台阶由沙盒登记，这里只要名字。
    reg.register(mw_world::BlockDef::solid("base:stone_slab", 0))
        .unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    reg
}
