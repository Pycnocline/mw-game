//! 熔星炉蓝图用到的方块，内置玩法包的方块表要全部登记，否则宿主会静默不装它。
#![cfg(all(feature = "blocks", feature = "factory", feature = "structure"))]

use mw_packs::{builtin, BlockStage};
use mw_world::Registry;

#[test]
fn builtin_packs_register_every_block_of_the_star_forge() {
    let packs = builtin();
    let plan = mw_runtime::resolve_packs(mw_runtime::ENGINE_VERSION, &packs.manifests()).unwrap();
    let mut reg = Registry::new();
    packs
        .register_blocks_at(&plan, BlockStage::Tail, &mut reg)
        .unwrap();
    assert!(mw_mod_structure::star_forge_blueprint(&reg).is_some());
}
