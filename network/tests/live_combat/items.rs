//! 测试侧物品表：读玩家库要和服务端用同一套编号。

use mw_mod_combat::host::{COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON};

/// 与服务端同样的追加顺序拼物品表：沙盒、各包物品，带工业线时再接后置分片物品。
pub fn item_table(packs: &[mw_runtime::PackManifest]) -> mw_items::ItemRegistry {
    let base = || {
        let mut catalog = mw_items::Catalog::default();
        mw_sandbox::append_items(&mut catalog).unwrap();
        catalog
    };
    if !packs.iter().any(|m| m.id == "machine") {
        let mut catalog = base();
        catalog
            .append(COMBAT_ITEMS_JSON, COMBAT_RECIPES_JSON)
            .unwrap();
        return catalog.build().unwrap().0;
    }
    let plan = mw_runtime::PackPlan {
        ordered: packs.to_vec(),
    };
    let packs = mw_packs::builtin();
    let (mut catalog, mut probe) = (base(), base());
    packs.append_items(&plan, &mut catalog).unwrap();
    packs.append_items(&plan, &mut probe).unwrap();
    let known = probe.build().unwrap().0;
    packs
        .append_late_items(&plan, &mut catalog, &known)
        .unwrap();
    catalog.build().unwrap().0
}
