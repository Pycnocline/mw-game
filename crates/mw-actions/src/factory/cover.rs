//! 机器面件的贴面、换件与取下：扣除或退还操作者背包里的面件物品。
//!
//! 工厂域在 `Kind::Configure` 上不记库存账；玩家一侧按 `Book::Keep` 生成 `Op::Take` / `Op::Give`，
//! 合并核对时允许 `Reason::Consume` 与 `Reason::Spawn`。换件先退旧件再扣新件；
//! 同一件只改设置时不动背包；背包放不下旧件或缺少新件时整条拒绝。创造模式不动背包。

use super::run::RECEIPT;
use super::{FactoryRequest, FactoryStages, FactoryViews};
use crate::base::player_ops::{player_part, Book};
use crate::{merge_allowed, Outcome, Part};
use mw_mod_factory::{
    apply_in, check_in, cover_item_key, parse_cover, FactoryDomain, Intent, COVER_PREFIX,
};
use mw_mod_player::{Mode, Op, PlayerDomain};
use mw_runtime::action::{Domain, Reason, Reject, ResKey};

/// 是否为面件设置文本（允许可选 `base:` 前缀）。
pub fn is_cover_spec(spec: &str) -> bool {
    spec.strip_prefix("base:")
        .unwrap_or(spec)
        .starts_with(COVER_PREFIX)
}

pub(super) fn run(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    if req.action.n != 1 {
        return Err(Reject::Invalid("一次操作一个面件"));
    }
    let spec = req
        .action
        .item
        .strip_prefix("base:")
        .unwrap_or(&req.action.item);
    let parsed = parse_cover(spec).ok_or(Reject::Invalid("面件设置格式错误"))?;
    let mut factory_op = req.action.clone();
    factory_op.item = spec.to_owned();
    let checked = check_in(
        v.factory,
        &Intent {
            expect_rev: None,
            op: factory_op,
        },
    )?;
    let factory = Part::of::<FactoryDomain>(&checked);
    let creative = v
        .base
        .player
        .core(req.player)
        .is_some_and(|c| c.mode == Mode::Creative);
    let mut ops = Vec::new();
    if !creative {
        let old = v.factory.cover_at(req.action.pos, parsed.face);
        let new = parsed.want.as_ref().map(cover_item_key);
        match (old, new) {
            (Some(old), Some(new)) if old == new => {}
            (old, new) => {
                if let Some(old_key) = old {
                    ops.push((
                        Op::Give {
                            key: ResKey::plain(old_key),
                            count: 1,
                        },
                        Book::Keep,
                    ));
                }
                if let Some(new_key) = new {
                    ops.push((
                        Op::Take {
                            key: ResKey::plain(new_key),
                            count: 1,
                        },
                        Book::Keep,
                    ));
                }
            }
        }
    }
    let mut plans = super::FactoryPlans::default();
    let mut player = player_part(&v.base, req.player, ops, &mut plans.base)?;
    if player.reads.is_empty() {
        player.reads.push(mw_runtime::Pin {
            scope: mw_mod_player::scope(req.player),
            rev: v.base.player.rev(req.player),
        });
    }
    // 面件贴在机器面上不算物品账本上的一件，进出按生成与消耗记。
    let merged = merge_allowed(
        &[Reason::Consume, Reason::Spawn],
        vec![factory, player],
        &req.expect,
        v,
    )?;
    let mut stages = FactoryStages::default();
    apply_in(v.factory, &mut stages.factory, &checked.plan)?;
    for plan in plans.base.player.iter().flatten() {
        PlayerDomain::apply(v.base.player, &mut stages.base.player, plan)?;
    }
    let mut output = vec![RECEIPT];
    output.extend(1u32.to_le_bytes());
    output.extend((v.factory.rev() + 1).to_le_bytes());
    Ok(Outcome {
        stages,
        ledger: merged.ledger,
        pins: merged.pins,
        touched: merged.touched,
        output,
        handoff: None,
    })
}
