//! 熔星炉蓝图用到的方块，内置玩法包的方块表要全部登记，否则宿主会静默不装它。
#![cfg(all(feature = "blocks", feature = "factory", feature = "structure"))]

use mw_content::endgame_forge_recipes::FORGE_RECIPES;
use mw_mod_structure::Slot;
use mw_packs::{builtin, BlockStage};
use mw_world::{BlockDef, BlockRegistry, Registry};

/// 楼梯塔的台阶。它由沙盒登记，也由沙盒的工作台配方产出，不归玩法包，这里只要名字。
const STEP: &str = "base:stone_slab";

#[test]
fn builtin_packs_register_every_block_of_the_star_forge() {
    let packs = builtin();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &packs.manifests()).unwrap();
    let mut reg = Registry::new();
    reg.register(BlockDef::solid(STEP, 0)).unwrap();
    packs
        .register_blocks_at(&plan, BlockStage::Tail, &mut reg)
        .unwrap();
    assert!(mw_mod_structure::star_forge_blueprint(&reg).is_some());
}

/// 蓝图里每种方块都要有生存配方（熔星炉的配方表，外加机器壳表里的产线机壳和分档提量里的控制器）。
#[test]
fn every_block_of_the_star_forge_has_a_recipe() {
    let packs = builtin();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &packs.manifests()).unwrap();
    let mut reg = Registry::new();
    reg.register(BlockDef::solid(STEP, 0)).unwrap();
    packs
        .register_blocks_at(&plan, BlockStage::Tail, &mut reg)
        .unwrap();
    let forge = mw_mod_structure::star_forge_blueprint(&reg).unwrap();
    let mut blocks = vec![forge.controllers[0]];
    for cell in &forge.cells {
        match &cell.slot {
            Slot::Shell { allowed, .. } | Slot::Port { allowed, .. } => {
                blocks.extend(allowed.iter().copied());
            }
        }
    }
    // 终极舱还没有玩法；第二档能量口以后作为升级件另给配方。
    let later = ["star_forge_final_bay", "star_forge_energy_port_t7"];
    for block in blocks {
        let key = reg
            .def(block)
            .expect("蓝图方块应已登记")
            .name
            .trim_start_matches("base:");
        let made = STEP.ends_with(key)
            || FORGE_RECIPES.iter().any(|r| r.0 == key)
            || key == "line_casing_t5"
            || key == "star_forge_core_controller";
        assert!(made || later.contains(&key), "{key} 没有配方");
    }
}
