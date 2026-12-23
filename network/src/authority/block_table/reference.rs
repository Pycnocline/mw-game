//! 宿主的参考方块注册表：按固定顺序登记地形调色板与基础方块，作为名称到定义的查表来源。

use anyhow::{anyhow, Result};
use mw_world::Registry;
use std::sync::LazyLock;

static REFERENCE: LazyLock<Result<Registry, String>> = LazyLock::new(build_reference);

/// 参考注册表的一份可改副本：新建世界时在它上面补齐各玩法包的方块。
pub(in crate::authority) fn build_reference() -> Result<Registry, String> {
    let mut reg = Registry::new();
    mw_worldgen::Palette::register(&mut reg)?;
    mw_sandbox::blocks::register_basic_blocks(&mut reg)?;
    mw_sandbox::doors::register_door_blocks(&mut reg)?;
    mw_sandbox::bed::register_bed_block(&mut reg)?;
    mw_sandbox::charge::register_charge_blocks(&mut reg)?;
    mw_sandbox::hopper::register_hopper_blocks(&mut reg)?;
    mw_sandbox::crafter::register_crafter_block(&mut reg)?;
    mw_sandbox::construction::register_construction_blocks(&mut reg)?;
    mw_sandbox::rail::register_rail_blocks(&mut reg)?;
    mw_circuit::register_blocks(&mut reg)?;
    mw_sandbox::campfire::register_campfire_blocks(&mut reg)?;
    mw_sandbox::casting_bed::register_casting_blocks(&mut reg)?;
    // 手动弃置点有独立伴随域，方块本身按普通实心方块挖掘并掉落。
    use mw_mod_containers::disposal::{BIN_BLOCK, SINK_BLOCK};
    for name in [BIN_BLOCK, SINK_BLOCK] {
        reg.register(mw_world::BlockDef::solid(name, 1))?;
    }
    mw_packs::vehicle::register_blocks(&mut reg)?;
    mw_packs::register_frequency_chest(&mut reg)?;
    mw_packs::register_drawer_blocks(&mut reg)?;
    mw_packs::register_machine_bodies(&mut reg)?;
    mw_packs::command_post::register_block(&mut reg)?;
    mw_voyage::blocks::register_blocks(&mut reg)?;
    // 铭刻附魔设施与典籍书架追加在末尾，不扰动既有方块编号。
    mw_sandbox::enchant::register_enchant_blocks(&mut reg)?;
    Ok(reg)
}

/// 名称到完整定义的参考注册表，物理按它给出下落、流体与需支撑属性。
pub(in crate::authority) fn reference() -> Result<&'static Registry> {
    REFERENCE
        .as_ref()
        .map_err(|e| anyhow!("block reference registry: {e}"))
}
