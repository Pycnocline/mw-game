//! 调度节点上的手持物品。命令只选动作和目标格，物品与程序一律取自权威背包。

use super::run::{run_checked, RECEIPT};
use super::{FactoryRequest, FactoryStages, FactoryViews, FACTORY, PROGRAM_KEY};
use crate::base::keys::res_key;
use crate::{merge_allowed, Outcome, Part};
use mw_mod_player::{Intent, Op, PlayerDomain};
use mw_runtime::action::{Domain, Pin, Reason, Reject, ResKey, Scope};

fn item(v: &FactoryViews<'_>, player: u64, slot: usize, name: &str) -> Result<ResKey, Reject> {
    let p = v.base.player.core(player).ok_or(Reject::Missing)?;
    let stack = p.active().inv.get(slot).ok_or(Reject::Missing)?;
    let key = res_key(v.base.player.registry(), stack);
    if key.item != name || stack.count == 0 {
        return Err(Reject::Missing);
    }
    Ok(key)
}

fn get<'a>(key: &'a ResKey, field: &str) -> Option<&'a [u8]> {
    key.data
        .iter()
        .find(|(k, _)| k == field)
        .map(|(_, v)| v.as_slice())
}

/// 改一件物品，工厂只读。日志只写玩家域，不推进工厂修订。
fn rewrite(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
    slot: usize,
    from: ResKey,
    field: &str,
    bytes: Vec<u8>,
) -> Result<Outcome<FactoryStages>, Reject> {
    let mut data = from.data.clone();
    data.retain(|(k, _)| k != field);
    data.push((field.to_owned(), bytes));
    let to = ResKey::new(from.item.clone(), data);
    let op = Op::RewriteSlot {
        slot: u16::try_from(slot).map_err(|_| Reject::Missing)?,
        from,
        to,
    };
    let checked = PlayerDomain::check(
        v.base.player,
        &Intent {
            player: req.player,
            expect_rev: None,
            op,
        },
    )?;
    let rev = v.factory.rev();
    let mut part = Part::of::<PlayerDomain>(&checked);
    part.reads.push(Pin {
        scope: Scope::whole(FACTORY),
        rev,
    });
    let merged = merge_allowed(
        &[Reason::Consume, Reason::Spawn],
        vec![part],
        &req.expect,
        v,
    )?;
    let mut stages = FactoryStages::default();
    PlayerDomain::apply(v.base.player, &mut stages.base.player, &checked.plan)?;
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

pub(super) fn disk(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    if req.action.n != 1 {
        return Err(Reject::Invalid("一次操作一张盘"));
    }
    let p = v
        .base
        .player
        .core(req.player)
        .ok_or(Reject::Missing)?
        .active();
    let held = item(v, req.player, p.selected, "dispatch_disk")?;
    let pos = req.action.pos;
    let spec = req.action.item.as_str();
    if spec == "disk:write" {
        let bytes = v.factory.disk_program(pos, None).ok_or(Reject::Missing)?;
        return rewrite(v, req, p.selected, held, PROGRAM_KEY, bytes);
    }
    let source = get(&held, PROGRAM_KEY)
        .filter(|bytes| bytes.len() <= mw_mod_factory::PROGRAM_BYTES_MAX)
        .ok_or(Reject::Missing)?;
    if spec == "disk:load" {
        // 工厂差量只记一条已核对的完整程序，重放不再去读当时的背包。
        let mut load = req.clone();
        load.action.item = std::str::from_utf8(source)
            .ok()
            .filter(|s| s.starts_with(mw_mod_factory::PROGRAM_MAGIC))
            .ok_or(Reject::Invalid("程序盘格式错误"))?
            .to_owned();
        return run_checked(v, &load);
    }
    let target = spec
        .strip_prefix("disk:copy:")
        .and_then(|s| s.parse::<usize>().ok())
        .filter(|&i| i != p.selected)
        .ok_or(Reject::Invalid("请选择另一张盘"))?;
    let dest = item(v, req.player, target, "dispatch_disk")?;
    // 窗口显示的空盘可能已换成另一张有内容的盘。
    if get(&dest, PROGRAM_KEY).is_some() {
        return Err(Reject::Conflict);
    }
    let bytes = v
        .factory
        .disk_program(pos, Some(source))
        .ok_or(Reject::Missing)?;
    rewrite(v, req, target, dest, PROGRAM_KEY, bytes)
}

pub(super) fn remote(
    v: &FactoryViews<'_>,
    req: &FactoryRequest,
) -> Result<Outcome<FactoryStages>, Reject> {
    use mw_mod_factory::{decode_bind, encode_bind, remote_order, RemoteError, BIND_KEY};

    if req.action.n != 1 {
        return Err(Reject::Invalid("一次操作一个请求器"));
    }
    let core = v.base.player.core(req.player).ok_or(Reject::Missing)?;
    let slot = core.active().selected;
    let held = item(v, req.player, slot, "route_remote_orderer")?;
    let desk = req.action.pos;
    if req.action.item == "remote:bind" {
        if !v.factory.route_desk(desk) {
            return Err(Reject::Invalid("目标不是请求台"));
        }
        return rewrite(v, req, slot, held, BIND_KEY, encode_bind(desk));
    }
    let (key, n) = req
        .action
        .item
        .strip_prefix("remote:order:")
        .and_then(|s| s.split_once(':'))
        .ok_or(Reject::Invalid("下单格式错误"))?;
    let count = n.parse().map_err(|_| Reject::Invalid("下单数量错误"))?;
    let bound = get(&held, BIND_KEY).and_then(decode_bind);
    let feet = core.pose.pos;
    if !feet.iter().all(|v| v.is_finite()) {
        return Err(Reject::Invalid("玩家位置无效"));
    }
    // 只转交规则给出的普通订单。目标仍需存在且有请求台，重放不再读玩家位置。
    let mut order = req.clone();
    order.action.item = remote_order(bound, desk, feet, key, count).map_err(|e| match e {
        RemoteError::NotBound | RemoteError::OtherDesk => Reject::Invalid("请求器未绑定此台"),
        RemoteError::OutOfZone => Reject::Invalid("超出请求台同区范围"),
        RemoteError::BadCount => Reject::Invalid("下单内容错误"),
    })?;
    run_checked(v, &order)
}
