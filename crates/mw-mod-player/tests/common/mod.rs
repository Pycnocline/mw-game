//! 测试共用：小物品表、状态构造、一次完整的 check、apply、commit。
#![allow(dead_code)]

use mw_items::{ItemRegistry, ItemStack};
use mw_mod_player::{
    commit, Intent, InvKind, InvOp, Op, PlayerCore, PlayerDomain, PlayerRead, PlayerStage,
    PlayersState, Pose,
};
use mw_runtime::{Checked, Domain, Reject};
use std::sync::Arc;

const ITEMS: &str = r#"{"items":[
 {"key":"log","name":"原木","category":"block","max_stack":64},
 {"key":"stone","name":"石头","category":"block","max_stack":64},
 {"key":"pick","name":"镐","category":"tool","max_stack":1,
  "tool":{"kind":"pickaxe","tier":1,"speed_pct":100,"max_durability":3}},
 {"key":"base:trinket_swift_belt_1","name":"腰带","category":"material","max_stack":1}
]}"#;

pub fn reg() -> Arc<ItemRegistry> {
    Arc::new(ItemRegistry::from_json(ITEMS).unwrap())
}

pub fn stack(r: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    ItemStack::new(r.id(key).unwrap(), n)
}

pub fn pose() -> Pose {
    Pose {
        pos: [1.5, 64.0, -3.5],
        yaw: 0.25,
        pitch: -0.5,
    }
}

pub fn state_with(players: &[u64]) -> PlayersState {
    let mut st = PlayersState::new(reg());
    for &p in players {
        st.insert(p, PlayerCore::new(pose()), 0);
    }
    st
}

pub fn intent(player: u64, op: Op) -> Intent {
    Intent {
        player,
        expect_rev: None,
        op,
    }
}

pub fn inv(kind: InvKind, slot: u16, slot2: u16, button: u8) -> Op {
    Op::Inv(InvOp {
        kind,
        slot,
        slot2,
        button,
    })
}

/// 核对、应用、提交一条意图，返回核对结果。
pub fn run(st: &mut PlayersState, i: &Intent) -> Result<Checked<mw_mod_player::Plan>, Reject> {
    let (checked, stage) = {
        let view: &dyn PlayerRead = &*st;
        let checked = PlayerDomain::check(view, i)?;
        let mut stage = PlayerStage::default();
        PlayerDomain::apply(view, &mut stage, &checked.plan)?;
        (checked, stage)
    };
    commit(st, stage, 1_000);
    Ok(checked)
}

/// 全部堆的某物品总件数（含光标与收纳包）。
pub fn total(st: &PlayersState, player: u64, key: &str) -> u64 {
    let r = st.registry();
    let id = r.id(key).unwrap();
    let c = st.core(player).unwrap();
    [&c.survival, &c.creative]
        .into_iter()
        .map(|p| {
            let held = p.cursor.0.filter(|s| s.item == id).map_or(0, |s| s.count);
            u64::from(p.inv.count(id) + p.pack.count(id) + held)
        })
        .sum()
}
