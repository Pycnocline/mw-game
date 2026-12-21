//! 冶炼结构蓝图与它的方块名表：无窗口宿主只靠这两样装蓝图，所以名表必须覆盖蓝图用到的每个方块。

use mw_mod_structure::{smelter_blueprint, smelter_blueprint_parts, StructureModule};
use mw_structure::Blueprint;
use mw_world::{BlockDef, Registry};

fn registry_of(names: &[String]) -> Registry {
    let mut reg = Registry::new();
    for n in names {
        reg.register(BlockDef::solid(n, 0)).unwrap();
    }
    reg
}

#[test]
fn the_name_list_registers_everything_the_blueprint_needs() {
    let (json, names) = smelter_blueprint_parts();
    let reg = registry_of(&names);
    assert!(Blueprint::from_json(&json, &reg).is_ok());
    // 方块表只有名表里的方块时，按方块表查也装得上，两条路径给同一份蓝图。
    assert_eq!(smelter_blueprint(&reg), Some(json));
}

#[test]
fn a_registry_missing_one_block_does_not_install_it() {
    let (_, mut names) = smelter_blueprint_parts();
    names.pop();
    assert!(smelter_blueprint(&registry_of(&names)).is_none());
}

#[test]
fn a_module_with_both_blueprints_builds_its_system() {
    let (json, names) = smelter_blueprint_parts();
    let module = StructureModule::new(vec![json], names, vec![]);
    assert!(module.create_system().is_ok());
}
