//! 测试共用：小物品表与单步执行辅助。

#![allow(dead_code)]

use mw_items::ItemRegistry;
use mw_mod_containers::{
    commit, Containers, ContainersDomain, ContainersStage, Dir, Intent, Kind, Plan,
};
use mw_runtime::action::{Checked, Domain, Reject, ResKey};
use std::sync::Arc;

pub const POS: [i32; 3] = [1, 2, 3];

pub fn items() -> Arc<ItemRegistry> {
    Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
            {"key":"stone","name":"石","category":"material","max_stack":64},
            {"key":"gear","name":"件","category":"material","max_stack":16},
            {"key":"pick","name":"镐","category":"tool","max_stack":1}
        ]}"#,
        )
        .unwrap(),
    )
}

pub fn plain(name: &str) -> ResKey {
    ResKey::plain(name)
}

pub fn worn(name: &str, wear: u8) -> ResKey {
    ResKey::new(name, vec![("tool.wear".into(), vec![wear, 0])])
}

/// 核对、应用、提交一个意图。
pub fn run(c: &mut Containers, intent: &Intent) -> Result<Checked<Plan>, Reject> {
    let checked = ContainersDomain::check(&*c, intent)?;
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&*c, &mut stage, &checked.plan)?;
    commit(c, stage, 0);
    Ok(checked)
}

/// 在 `POS` 建一个 `slots` 格的箱子，并按 `(槽, 物品, 数量)` 放入内容。
pub fn world_with(slots: u32, fill: &[(u32, ResKey, u32)]) -> Containers {
    let mut c = Containers::new(items());
    let create = Intent::Create {
        pos: POS,
        kind: Kind::Chest,
        slots,
    };
    run(&mut c, &create).unwrap();
    for (slot, key, count) in fill {
        let put = Intent::Transfer {
            pos: POS,
            slot: *slot,
            count: *count,
            dir: Dir::FromPlayer,
            key: key.clone(),
            expect: None,
        };
        run(&mut c, &put).unwrap();
    }
    c
}

pub fn slot(c: &Containers, i: usize) -> Option<(ResKey, u32)> {
    c.get(POS)?.keyed().get(i).cloned().flatten()
}
