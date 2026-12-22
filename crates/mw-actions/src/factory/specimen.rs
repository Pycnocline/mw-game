//! 个体在背包与站点之间进出。命令只说放哪种、取哪种，个体数据取自权威背包或站点。

use super::run::RECEIPT;
use super::{FactoryRequest, FactoryStages, FactoryViews};
use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::{merge_allowed, Outcome, Part};
use mw_mod_factory::{apply_in, check_in, FactoryDomain, Intent, SPECIMEN_LOG, SPECIMEN_REQUEST};
use mw_mod_player::{Op, PlayerDomain};
use mw_runtime::action::{Domain, Reason, Reject, ResKey};
use mw_runtime::sites::specimen::SPECIMEN_DATA;

/// 页面按钮键：放入或取出，以及性别。
fn parse(key: &str) -> Option<(bool, Option<bool>)> {
    Some(match key {
        "specimen_queen" => (false, Some(true)),
        "specimen_drone" => (false, Some(false)),
        "specimen_take" => (true, None),
        "specimen_take_queen" => (true, Some(true)),
        "specimen_take_drone" => (true, Some(false)),
        _ => return None,
    })
}

fn data(key: &ResKey) -> Option<&[u8]> {
    let found = key.data.iter().find(|(k, _)| k == SPECIMEN_DATA)?;
    Some(&found.1)
}

pub(super) fn run(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    let (take, female) = req
        .action
        .item
        .strip_prefix(SPECIMEN_REQUEST)
        .and_then(parse)
        .ok_or(Reject::Invalid("未知个体操作"))?;
    if req.action.n != 1 {
        return Err(Reject::Invalid("一次搬一只"));
    }
    let pos = req.action.pos;
    let (key, player_op) = if take {
        let (item, bytes) = v.factory.specimen(pos, female).ok_or(Reject::Missing)?;
        let key = ResKey::new(item, vec![(SPECIMEN_DATA.into(), bytes)]);
        let op = Op::Give {
            key: key.clone(),
            count: 1,
        };
        (key, op)
    } else {
        let want = match female {
            Some(true) => "bee_queen",
            _ => "bee_drone",
        };
        let inv = &v
            .base
            .player
            .core(req.player)
            .ok_or(Reject::Missing)?
            .active()
            .inv;
        let (slot, key) = (0..inv.len())
            .filter_map(|i| Some((i, res_key(v.base.player.registry(), inv.get(i)?))))
            .find(|(_, k)| k.item == want && data(k).is_some())
            .ok_or(Reject::Missing)?;
        let op = Op::TakeSlot {
            slot: u16::try_from(slot).map_err(|_| Reject::Missing)?,
            key: key.clone(),
            count: 1,
        };
        (key, op)
    };
    let bytes = data(&key).ok_or(Reject::Missing)?;
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    let way = if take { "take" } else { "put" };
    let mut op = req.action.clone();
    op.item = format!("{SPECIMEN_LOG}{way}:{}:{hex}", key.item);
    let checked = check_in(
        v.factory,
        &Intent {
            expect_rev: None,
            op,
        },
    )?;
    let factory = Part::of::<FactoryDomain>(&checked);
    let mut plans = super::FactoryPlans::default();
    let player = player_part(
        &v.base,
        req.player,
        vec![(player_op, Book::Keep)],
        &mut plans.base,
    )?;
    // 个体在站点里不算物品账本上的一件，进出按生成与消耗记。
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
