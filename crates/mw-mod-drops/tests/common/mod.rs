//! 测试共用：小物品表、意图构造与单步执行辅助。
#![allow(dead_code)]

use mw_drops::Field;
use mw_items::ItemRegistry;
use mw_mod_drops::{commit, DropsDomain, DropsStage, DropsSystem, Intent, Plan};
use mw_runtime::action::{Checked, Domain, Reject, ResKey};
use mw_runtime::{coord, Coord};
use std::sync::Arc;

pub fn items() -> Arc<ItemRegistry> {
    Arc::new(
        ItemRegistry::from_json(
            r#"{"items":[
            {"key":"stone","name":"石","category":"material","max_stack":64},
            {"key":"gear","name":"件","category":"material","max_stack":16}
        ]}"#,
        )
        .unwrap(),
    )
}

pub fn plain(n: &str) -> ResKey {
    ResKey::plain(n)
}

pub fn dyed(n: &str, c: u8) -> ResKey {
    ResKey::new(n, vec![("bag.color".into(), vec![c])])
}

pub fn sys() -> DropsSystem {
    DropsSystem::empty().with_items(items())
}

pub fn run(s: &mut DropsSystem, intent: &Intent) -> Result<Checked<Plan>, Reject> {
    let checked = DropsDomain::check(&*s, intent)?;
    let mut stage = DropsStage::default();
    DropsDomain::apply(&*s, &mut stage, &checked.plan)?;
    commit(s, stage, 0);
    Ok(checked)
}

pub fn spawn(key: ResKey, count: u32, delay_ms: u32) -> Intent {
    Intent::Spawn {
        pos: [0.5, 5.0, 0.5],
        vel: [0.0; 3],
        key,
        count,
        delay_ms,
    }
}

pub fn take(id: u64, max: u32) -> Intent {
    Intent::Take {
        id,
        max,
        expect: None,
    }
}

pub struct Flat;
impl Field for Flat {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] < 0
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}

pub struct Floor(pub i32);
impl Field for Floor {
    fn solid(&self, c: [Coord; 3]) -> bool {
        c[1] <= coord(self.0)
    }
    fn wet(&self, _: [Coord; 3]) -> bool {
        false
    }
    fn flow(&self, _: [Coord; 3]) -> [f32; 2] {
        [0.0; 2]
    }
}
