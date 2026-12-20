//! 按操作表驱动各域：检查、合并核对、应用。

use crate::{merge, spec, HandoffKind, Lookup, Outcome, Part, Request};
use mw_runtime::action::Reject;

/// 宿主与领域的接线，由接线 PR 实现。
///
/// `Views` 是各域只读视图的合集，`Stages` 是各域暂存差量的合集，
/// `Plans` 存放检查阶段产出的各域计划。三者的具体字段在 B1–B4 合入后加入。
pub trait Wiring {
    /// 只读视图合集，同时回答修订、现有量与容量。
    type Views: ?Sized + Lookup;
    /// 各域暂存差量的合集。
    type Stages: Default;
    /// 各域计划的合集。
    type Plans: Default;

    /// 触达与视线等先于各域的核对，默认放行。
    fn guard(&self, _views: &Self::Views, _req: &Request) -> Result<(), Reject> {
        Ok(())
    }

    /// 调域的 `check`，把计划存入 `plans`，返回合并用的摘要。
    fn check(
        &self,
        views: &Self::Views,
        req: &Request,
        domain: &'static str,
        plans: &mut Self::Plans,
    ) -> Result<Part, Reject>;

    /// 调域的 `apply`，在 `stages` 上叠加。
    fn apply(
        &self,
        views: &Self::Views,
        req: &Request,
        domain: &'static str,
        plans: &Self::Plans,
        stages: &mut Self::Stages,
    ) -> Result<(), Reject>;

    /// 回执输出，默认为空。
    fn output(&self, _req: &Request, _plans: &Self::Plans) -> Vec<u8> {
        Vec::new()
    }

    /// 交接类别，默认为普通操作。
    fn handoff(&self, _req: &Request, _plans: &Self::Plans) -> Option<HandoffKind> {
        None
    }
}

/// 执行一次请求：`guard` → 按表检查 → 合并核对 → 按表应用。
/// 任何一步拒绝都返回 `Err`，此时没有任何状态被改动。
pub fn run<W: Wiring>(
    wiring: &W,
    views: &W::Views,
    req: &Request,
) -> Result<Outcome<W::Stages>, Reject> {
    let table = spec(req.action.kind());
    wiring.guard(views, req)?;
    let mut plans = W::Plans::default();
    let mut parts = Vec::with_capacity(table.check.len());
    for &domain in table.check {
        parts.push(wiring.check(views, req, domain, &mut plans)?);
    }
    let merged = merge(table, parts, &req.expect, views)?;
    let mut stages = W::Stages::default();
    for &domain in table.apply {
        wiring.apply(views, req, domain, &plans, &mut stages)?;
    }
    Ok(Outcome {
        stages,
        ledger: merged.ledger,
        pins: merged.pins,
        touched: merged.touched,
        output: wiring.output(req, &plans),
        handoff: wiring.handoff(req, &plans),
    })
}
