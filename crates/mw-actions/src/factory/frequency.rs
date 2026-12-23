//! 同频窗口：只有手持目标允许远程使用，货物仍以玩家域与工厂域的守恒账逐键核对。

use super::{FactoryPlans, FactoryRequest, FactoryStages, FactoryViews, FACTORY};
use crate::base::keys::res_key;
use crate::base::player_ops::{player_part, Book};
use crate::reach::{check_aim_shaped, check_aim_within, terrain_sight, Sight, SightBoxes};
use crate::{merge_allowed, Outcome, Part};
use mw_mod_factory::frequency::{Command, Hand, Operation, Visit, DATA_KEY, HAND};
use mw_mod_player::{Op, PlayerDomain};
use mw_runtime::action::{Domain, Ledger, Pin, Place, Reason, Reject, ResKey, Scope};

/// 直接查看实体箱与操作实体箱执行相同的触达及视线检查，远程访问需要付费开袋。
pub fn check_frequency_chest(
    mut feet: [f32; 3],
    pos: [i32; 3],
    boxes: &SightBoxes<'_>,
) -> Result<(), Reject> {
    feet[1] += mw_player::PlayerConfig::default().eye_height;
    check_aim_shaped(feet, pos, Sight::Block, boxes)
}

fn hand(key: &ResKey) -> Option<Hand> {
    if key.item != "freq_pouch" {
        return None;
    }
    let data = key
        .data
        .iter()
        .find(|(k, _)| k == DATA_KEY)
        .map(|(_, v)| v.as_slice());
    Hand::read(data)
}

pub(super) fn run(
    views: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    let line = &req.action.item;
    let cmd = Command::parse(line).ok_or(Reject::Invalid("同频设置无效"))?;
    if req.action.n != 1 {
        return Err(Reject::Invalid("每次只操作一个同频入口"));
    }
    let player = req.player;
    let pos = req.action.pos;
    let base = &views.base;
    let reg = base.player.registry();
    let inv = base.player.core(player).ok_or(Reject::Missing)?.active();
    let mut from = None;
    // 关窗和换手可在同一帧到达。撤销本人许可不消耗物品，也不依赖当前手持。
    let charge = if pos == HAND && cmd.op == Operation::Close {
        0
    } else if pos == HAND {
        let stack = inv.held().ok_or(Reject::Missing)?;
        let key = res_key(reg, stack);
        let bag = hand(&key).ok_or(Reject::Missing)?;
        if cmd.op == Operation::Pair || (cmd.op != Operation::Tune && bag.code != cmd.code) {
            return Err(Reject::Conflict);
        }
        from = Some(key);
        bag.charge
    } else {
        if !matches!(
            cmd.op,
            Operation::Pair | Operation::Put(..) | Operation::Take(..)
        ) {
            return Err(Reject::Invalid("需要手持同频袋"));
        }
        let id = base.terrain.block(pos).ok_or(Reject::Missing)?;
        if !views.factory.frequency_chest(id.0) {
            return Err(Reject::Missing);
        }
        let eye = base.eye(player).ok_or(Reject::Missing)?;
        let aimed = [pos];
        let boxes = terrain_sight(base.terrain, &aimed);
        check_aim_within(base.reach(player), eye, pos, Sight::Block, &boxes)?;
        0
    };
    let visit = Visit {
        player,
        pos,
        line,
        now: req.now_ms,
        charge,
    };
    let left = views.factory.frequency(visit).ok_or(Reject::Conflict)?;
    let pin = Pin {
        scope: Scope::whole(FACTORY),
        rev: views.factory.rev(),
    };
    let mut factory = Part {
        domain: FACTORY,
        reads: vec![pin],
        writes: vec![pin],
        ledger: Ledger::default(),
    };
    let mut ops = Vec::new();
    let mut allowed: &[Reason] = &[];
    match cmd.op {
        Operation::Pair | Operation::Close => {}
        Operation::Open | Operation::Tune => {
            let from = from.ok_or(Reject::Missing)?;
            let mut data = from.data.clone();
            data.retain(|(k, _)| k != DATA_KEY);
            data.push((
                DATA_KEY.to_owned(),
                Hand {
                    code: cmd.code,
                    charge: left,
                }
                .bytes(),
            ));
            let to = ResKey::new("freq_pouch", data);
            let slot = u16::try_from(inv.selected).map_err(|_| Reject::Missing)?;
            ops.push((Op::RewriteSlot { slot, from, to }, Book::Keep));
            allowed = &[Reason::Consume, Reason::Spawn];
        }
        Operation::Put(item, count) | Operation::Take(item, count) => {
            let key = ResKey::plain(item);
            let delta = i64::from(count);
            let putting = matches!(cmd.op, Operation::Put(..));
            factory.ledger.push(
                key.clone(),
                Place::Machine(pos),
                if putting { delta } else { -delta },
            );
            let op = if putting {
                Op::Take { key, count }
            } else {
                Op::Give { key, count }
            };
            ops.push((op, Book::Transfer));
        }
    }
    let mut plans = FactoryPlans::default();
    let player_part = player_part(base, player, ops, &mut plans.base)?;
    let merged = merge_allowed(allowed, vec![factory, player_part], &req.expect, views)?;
    let mut stages = FactoryStages {
        factory: visit.stage(),
        ..Default::default()
    };
    for plan in plans.base.player.iter().flatten() {
        PlayerDomain::apply(base.player, &mut stages.base.player, plan)?;
    }
    let mut output = vec![super::run::RECEIPT];
    output.extend(1u32.to_le_bytes());
    output.extend((pin.rev + 1).to_le_bytes());
    Ok(Outcome {
        stages,
        ledger: merged.ledger,
        pins: merged.pins,
        touched: merged.touched,
        output,
        handoff: None,
    })
}
