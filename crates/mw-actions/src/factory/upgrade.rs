//! 原地换档：背包里更高档的同种机器换下世界里那台，旧机器回背包。
//!
//! 账本里机器坐标进一台新的、出一台旧的，与背包两笔对冲。创造模式不动背包。
//! 方块本身由宿主写进世界；工厂域只记下这格要换，库存、在做的批次和设置跟过去。

use super::run::RECEIPT;
use super::{FactoryRequest, FactoryStages, FactoryViews};
use crate::base::player_ops::{player_part, Book};
use crate::{merge_allowed, Outcome, Part};
use mw_mod_factory::{apply_in, check_in, machine_tier, tier_name, FactoryDomain, Intent, Kind};
use mw_mod_player::{Mode, Op, PlayerDomain};
use mw_runtime::action::{Domain, Place, Reject, ResKey};

pub(super) fn run(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    debug_assert_eq!(req.action.kind, Kind::Upgrade);
    let pos = req.action.pos;
    let new_item = req.action.item.trim_start_matches("base:");
    let old_block = v.factory.machine_block(pos).ok_or(Reject::Missing)?;
    let (family, tier) = machine_tier(new_item);
    let old_item = (1..tier)
        .map(|n| tier_name(family, n))
        .find(|name| {
            let id = v.base.terrain.block_id(&format!("base:{name}"));
            id.is_some_and(|id| id.0 == old_block)
        })
        .ok_or(Reject::Invalid("要换上的须是更高档的同种机器"))?;
    let new_block = v.base.terrain.block_id(&format!("base:{new_item}"));
    new_block.ok_or(Reject::Invalid("这种机器没有方块"))?;

    let checked = check_in(
        v.factory,
        &Intent {
            expect_rev: None,
            op: req.action.clone(),
        },
    )?;
    let mut factory = Part::of::<FactoryDomain>(&checked);
    let creative = v
        .base
        .player
        .core(req.player)
        .is_some_and(|c| c.mode == Mode::Creative);
    let mut ops = Vec::new();
    if !creative {
        let (new_key, old_key) = (ResKey::plain(new_item), ResKey::plain(old_item));
        let place = Place::Machine(pos);
        factory.ledger.push(new_key.clone(), place, 1);
        factory.ledger.push(old_key.clone(), place, -1);
        let take = Op::Take {
            key: new_key,
            count: 1,
        };
        let give = Op::Give {
            key: old_key,
            count: 1,
        };
        ops.push((take, Book::Transfer));
        ops.push((give, Book::Transfer));
    }
    let mut plans = super::FactoryPlans::default();
    let player = player_part(&v.base, req.player, ops, &mut plans.base)?;
    let merged = merge_allowed(&[], vec![factory, player], &req.expect, v)?;
    let mut stages = FactoryStages::default();
    apply_in(v.factory, &mut stages.factory, &checked.plan)?;
    for plan in plans.base.player.iter().flatten() {
        PlayerDomain::apply(v.base.player, &mut stages.base.player, plan)?;
    }
    let rev = v.factory.rev() + 1;
    let mut output = vec![RECEIPT];
    output.extend(1u32.to_le_bytes());
    output.extend(rev.to_le_bytes());
    Ok(Outcome {
        stages,
        ledger: merged.ledger,
        pins: merged.pins,
        touched: merged.touched,
        output,
        handoff: None,
    })
}
