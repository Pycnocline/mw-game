//! 手动确认弃置和整批取回。窗口与权威端使用同一个稳定物品键核对手持快照。
use super::{
    keys::res_key,
    player_ops::{player_part, Book},
    BasePlans, BaseViews,
};
use crate::{
    table::{CONTAINERS, PLAYER},
    ContainerOp, Part, Request,
};
use mw_items::{ItemRegistry, PlayerInv};
use mw_mod_containers::{
    disposal::{Disposal, BIN_BLOCK},
    CONTAINERS_ID,
};
use mw_mod_player::Op;
use mw_runtime::action::{Pin, Reject, ResKey, Scope, ScopeKey};

const CONFIRM: u8 = 20;
/// 取回目标点当前全部有效记录。
pub const RECOVER_BIN: ContainerOp = ContainerOp {
    kind: 21,
    slot: 0,
    count: 1,
};

pub(crate) fn handles(kind: u8) -> bool {
    matches!(kind, 20 | 21)
}

#[derive(Clone, Debug)]
pub(crate) struct Plan {
    pub pos: [i32; 3],
    pub site: Disposal,
    ops: Vec<Op>,
}

// 命令的数量字段在确认时用作旧窗口检查。长度分隔，跨注册顺序一致。
// 不以此值授予权限或决定数量，实际扣料完全取自权威背包。
fn stamp(key: &ResKey, count: u32) -> u32 {
    let mut h = 2166136261u32;
    let mut field = |bytes: &[u8]| {
        for b in (bytes.len() as u64)
            .to_le_bytes()
            .into_iter()
            .chain(bytes.iter().copied())
        {
            h = (h ^ u32::from(b)).wrapping_mul(16777619);
        }
    };
    field(key.item.as_bytes());
    for (k, v) in &key.data {
        field(k.as_bytes());
        field(v);
    }
    field(&count.to_le_bytes());
    h
}

/// 对窗口显示的整堆生成确认命令。空手时禁用确认按钮。
pub fn confirm_bin(reg: &ItemRegistry, inv: &PlayerInv) -> Option<ContainerOp> {
    let stack = inv.held()?;
    Some(ContainerOp {
        kind: CONFIRM,
        slot: inv.selected.try_into().ok()?,
        count: stamp(&res_key(reg, stack), stack.count),
    })
}

fn part(v: &BaseViews<'_>, pos: [i32; 3]) -> Part {
    let scope = Scope {
        domain: CONTAINERS_ID,
        key: ScopeKey::Block(pos),
    };
    Part {
        domain: CONTAINERS,
        reads: vec![],
        writes: vec![Pin {
            scope,
            rev: v.containers.rev(pos),
        }],
        ledger: Default::default(),
    }
}

pub(super) fn clear(v: &BaseViews<'_>, pos: [i32; 3], plans: &mut BasePlans) -> Part {
    plans.disposal = Some(Plan {
        pos,
        site: Disposal::default(),
        ops: vec![],
    });
    part(v, pos)
}

pub(super) fn check(
    v: &BaseViews<'_>,
    req: &Request,
    domain: &str,
    pos: [i32; 3],
    op: ContainerOp,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    if domain == PLAYER {
        let plan = plans.disposal.as_mut().ok_or(Reject::Missing)?;
        let ops = plan.ops.drain(..).map(|op| (op, Book::Keep)).collect();
        return player_part(v, req.player, ops, plans);
    }
    let block = v.terrain.block(pos).ok_or(Reject::Missing)?;
    if domain != CONTAINERS || v.terrain.block_id(BIN_BLOCK) != Some(block) {
        return Err(Reject::Invalid("目标不是弃物槽"));
    }
    let mut site = v.containers.disposal(pos).cloned().unwrap_or_default();
    let reg = v.player.registry();
    let inv = v.player.core(req.player).ok_or(Reject::Missing)?.active();
    let ops = if op == RECOVER_BIN {
        let items = site.recover(req.now_ms);
        if items.is_empty() {
            return Err(Reject::Missing);
        }
        items
            .into_iter()
            .map(|(key, count)| Op::Give { key, count })
            .collect()
    } else if op.kind == CONFIRM && confirm_bin(reg, inv) == Some(op) {
        let stack = inv.held().ok_or(Reject::Missing)?;
        let key = res_key(reg, stack);
        site.append(req.now_ms, key.clone(), stack.count)
            .map_err(Reject::Invalid)?;
        vec![Op::TakeSlot {
            slot: op.slot,
            key,
            count: stack.count,
        }]
    } else {
        return Err(Reject::Invalid("确认已失效"));
    };
    plans.disposal = Some(Plan { pos, site, ops });
    Ok(part(v, pos))
}
