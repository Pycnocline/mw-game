//! 按表驱动工厂窗口操作：守卫 → 检查 → 合并核对 → 应用。

use super::{FactoryPlans, FactoryRequest, FactoryStages, FactoryViews};
use crate::base::player_ops::{player_part, Book};
use crate::reach::{check_aim_within, terrain_sight, Sight};
use crate::table::PLAYER;
use crate::{merge_allowed, Lookup, Outcome, Part};
use mw_mod_factory::{apply_in, check_in, FactoryDomain, FactoryOp, Intent, Kind, FACTORY_ID};
use mw_mod_player::{Op, PlayerDomain};
use mw_runtime::action::{Domain, Place, Reject, ResKey};

/// 工厂域名，操作表里的域。
pub const FACTORY: &str = FACTORY_ID;

/// 检查与应用顺序：先工厂（定件数），再玩家（做同一个件数）。
const ORDER: [&str; 2] = [FACTORY, PLAYER];

/// 回执首字节。
pub(super) const RECEIPT: u8 = 17;

/// 手持下单无需取地形。绑定、普通下单与模块设置仍须检查近距触达及视线。
/// 此处只分流，执行时另查权威背包内的请求器、绑定和玩家位置。
pub fn is_remote_order(kind: Kind, spec: &str) -> bool {
    kind == Kind::Configure && spec.starts_with("remote:order:")
}

/// 执行一次工厂窗口请求。任何一步拒绝都返回 `Err`，此时没有任何状态被改动。
pub fn run_factory(
    views: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    if is_remote_order(req.action.kind, &req.action.item) {
        return super::held::remote(views, req);
    }
    if req.action.kind == Kind::Configure && req.action.item.starts_with("freq:") {
        return super::frequency::run(views, req);
    }
    if req.action.kind == Kind::Configure
        && req
            .action
            .item
            .trim_start_matches("base:")
            .starts_with(mw_mod_factory::frequency::RECORD)
    {
        return Err(Reject::Invalid("同频日志不能作为设置命令"));
    }
    let spec = req.action.item.trim_start_matches("base:");
    if req.action.kind == Kind::Configure && spec.starts_with(mw_mod_factory::SPECIMEN_LOG) {
        return Err(Reject::Invalid("个体差量不能作为设置命令"));
    }
    guard(views, req)?;
    if req.action.kind == Kind::Configure
        && req
            .action
            .item
            .starts_with(mw_mod_factory::SPECIMEN_REQUEST)
    {
        return super::specimen::run(views, req);
    }
    if req.action.kind == Kind::Upgrade {
        return super::upgrade::run(views, req);
    }
    if req.action.kind == Kind::Configure && req.action.item == "remote:bind" {
        return super::held::remote(views, req);
    }
    if req.action.kind == Kind::Configure && req.action.item.starts_with("disk:") {
        return super::held::disk(views, req);
    }
    if req.action.kind == Kind::Configure && super::is_disk_program(&req.action.item) {
        return Err(Reject::Invalid("程序内容必须取自手持盘"));
    }
    if req.action.kind == Kind::Configure && super::cover::is_cover_spec(&req.action.item) {
        return super::cover::run(views, req);
    }
    run_checked(views, req)
}

pub(super) fn run_checked(
    views: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    let mut plans = FactoryPlans::default();
    let mut parts = Vec::with_capacity(ORDER.len());
    for domain in ORDER {
        parts.push(check(views, req, domain, &mut plans)?);
    }
    let merged = merge_allowed(&[], parts, &req.expect, views)?;
    let mut stages = FactoryStages::default();
    for domain in ORDER {
        apply(views, domain, &plans, &mut stages)?;
    }
    let n = plans.factory.as_ref().map_or(0, |p| p.op.n);
    let mut output = vec![RECEIPT];
    output.extend(n.to_le_bytes());
    output.extend((views.factory.rev() + 1).to_le_bytes());
    Ok(Outcome {
        stages,
        ledger: merged.ledger,
        pins: merged.pins,
        touched: merged.touched,
        output,
        handoff: None,
    })
}

/// 机器方块要在玩家触达与视线内，与箱子一样。
fn guard(v: &FactoryViews<'_>, req: &FactoryRequest) -> Result<(), Reject> {
    let eye = v.base.eye(req.player).ok_or(Reject::Missing)?;
    let pos = v.seat.unwrap_or(req.action.pos);
    let aim = [pos];
    let boxes = terrain_sight(v.base.terrain, &aim);
    check_aim_within(v.base.reach(req.player), eye, pos, Sight::Block, &boxes)
}

fn check(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
    domain: &'static str,
    plans: &mut FactoryPlans,
) -> Result<Part, Reject> {
    match domain {
        FACTORY => check_factory(v, req, plans),
        PLAYER => check_player(v, req, plans),
        _ => Err(Reject::Invalid("操作表与接线不符")),
    }
}

/// 物品名对应的背包键。窗口里的名字不带命名空间前缀与附加数据。
fn key_of(name: &str) -> ResKey {
    ResKey::plain(name.strip_prefix("base:").unwrap_or(name))
}

fn check_factory(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
    plans: &mut FactoryPlans,
) -> Result<Part, Reject> {
    let mut op = req.action.clone();
    op.item = key_of(&op.item).item;
    // 放入与加燃料不能超过背包里的现有量。取走由工厂域按输出口库存截断，背包放不下由玩家域整条拒绝。
    if matches!(op.kind, Kind::Insert | Kind::Fuel) {
        let stock = v
            .stock(&Place::Inventory(req.player), &key_of(&op.item))
            .ok_or(Reject::Missing)?;
        op.n = op.n.min(u32::try_from(stock.max(0)).unwrap_or(u32::MAX));
    }
    let checked = check_in(
        v.factory,
        &Intent {
            expect_rev: None,
            op,
        },
    )?;
    let part = Part::of::<FactoryDomain>(&checked);
    plans.factory = Some(checked.plan);
    Ok(part)
}

fn check_player(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
    plans: &mut FactoryPlans,
) -> Result<Part, Reject> {
    let plan = plans.factory.as_ref().ok_or(Reject::Missing)?;
    let FactoryOp { kind, item, n, .. } = &plan.op;
    let op = match kind {
        Kind::Take | Kind::Withdraw => Op::Give {
            key: key_of(item),
            count: *n,
        },
        Kind::Insert | Kind::Fuel => Op::Take {
            key: key_of(item),
            count: *n,
        },
        // 选配方、使用与设置不改背包，载入时仍要核对读到的手持物。
        // 换档走 `upgrade`，不会到这里。
        Kind::Upgrade => return Err(Reject::Invalid("换档不走窗口路径")),
        Kind::Choose | Kind::Use | Kind::Configure => {
            let mut part = player_part(&v.base, req.player, Vec::new(), &mut plans.base)?;
            part.reads.push(mw_runtime::Pin {
                scope: mw_mod_player::scope(req.player),
                rev: v.base.player.rev(req.player),
            });
            return Ok(part);
        }
    };
    player_part(
        &v.base,
        req.player,
        vec![(op, Book::Transfer)],
        &mut plans.base,
    )
}

fn apply(
    v: &FactoryViews<'_>,
    domain: &'static str,
    plans: &FactoryPlans,
    stages: &mut FactoryStages,
) -> Result<(), Reject> {
    match domain {
        FACTORY => {
            let plan = plans.factory.as_ref().ok_or(Reject::Missing)?;
            apply_in(v.factory, &mut stages.factory, plan)
        }
        PLAYER => {
            for plan in plans.base.player.iter().flatten() {
                PlayerDomain::apply(v.base.player, &mut stages.base.player, plan)?;
            }
            Ok(())
        }
        _ => Err(Reject::Invalid("未知的域")),
    }
}
