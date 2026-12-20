//! 测试共用：状态构造与一次完整的 check、apply、commit。
#![allow(dead_code)]

use mw_mod_vitals::*;
use mw_runtime::{Checked, Domain, Reject};

pub fn state_with(players: &[u64]) -> VitalsState {
    let mut st = VitalsState::new(VitalsConfig::default());
    for &p in players {
        st.insert(p, VitalsRec::fresh(st.config()), 0);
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

pub fn dmg(amount: u32, cause: DamageSource) -> Op {
    Op::Damage { amount, cause }
}

pub fn tick(dt_ms: u32, env: Surroundings) -> Op {
    Op::Tick { dt_ms, env }
}

/// 核对、应用、提交一条意图，返回核对结果。
pub fn run(st: &mut VitalsState, i: &Intent) -> Result<Checked<Plan>, Reject> {
    let (checked, stage) = {
        let view: &dyn VitalsRead = &*st;
        let checked = VitalsDomain::check(view, i)?;
        let mut stage = VitalsStage::default();
        VitalsDomain::apply(view, &mut stage, &checked.plan)?;
        (checked, stage)
    };
    commit(st, stage, 1_000);
    Ok(checked)
}
