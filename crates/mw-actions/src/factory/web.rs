//! 网页控制台的远程操作：只改工厂域，不看玩家的位置、视线和背包。
//!
//! 网页指令没有会话，玩家可能不在线，所以不能走 [`super::run_factory`] 的触达核对。这里只放行
//! 两类设置：给机器选配方（`Kind::Choose`）和调度节点设置（`route:` 开头的 `Kind::Configure`）。
//! 它们与窗口里的同类操作落到同一个工厂域计划，规则和账本相同；整盘程序、盘片、手持下单、
//! 同频日志等需要手持物或位置的设置一律拒绝。授权（谁能改哪一格）由宿主在调用前核对。

use mw_mod_factory::{
    apply_in, check_in, FactoryOp, FactoryRead, FactoryStage, Intent, Kind, ROUTE_PREFIX,
};
use mw_runtime::action::Reject;

/// 网页能下达的操作：选配方，或不含整盘程序的 `route:` 设置。
pub fn web_allows(kind: Kind, item: &str) -> bool {
    match kind {
        Kind::Choose => true,
        Kind::Configure => {
            item.starts_with(ROUTE_PREFIX) && !super::is_disk_program(item) && item.len() <= 200
        }
        _ => false,
    }
}

/// 核对并暂存一条网页操作，返回工厂域差量。被拒时没有任何状态被改动。
pub fn run_factory_web(view: &dyn FactoryRead, op: FactoryOp) -> Result<FactoryStage, Reject> {
    if !web_allows(op.kind, &op.item) {
        return Err(Reject::Invalid("网页不能下达这种操作"));
    }
    let checked = check_in(
        view,
        &Intent {
            expect_rev: None,
            op,
        },
    )?;
    let mut stage = FactoryStage::default();
    apply_in(view, &mut stage, &checked.plan)?;
    Ok(stage)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_recipe_choices_and_route_settings_pass() {
        assert!(web_allows(Kind::Choose, "recipe:3"));
        assert!(web_allows(Kind::Configure, "route:order:copper_dust:4"));
        assert!(web_allows(
            Kind::Configure,
            "route:add:maintain:copper_dust:9"
        ));
        for bad in [
            "disk:write",
            "remote:bind",
            "remote:order:copper_dust:4",
            "freq:set:1",
            "mw-route-program 1\nroute:add:desk",
            "base:mw-route-program 1",
            "filter:iron",
        ] {
            assert!(!web_allows(Kind::Configure, bad), "{bad}");
        }
        for kind in [
            Kind::Insert,
            Kind::Fuel,
            Kind::Take,
            Kind::Withdraw,
            Kind::Use,
        ] {
            assert!(!web_allows(kind, "route:order:copper_dust:4"), "{kind:?}");
        }
    }
}
