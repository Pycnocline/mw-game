//! 回执字节与交接类别。只由请求与计划决定，原号重试得到同样的字节。

use crate::base::BasePlans;
use crate::{Action, HandoffKind, Request};
use mw_mod_player::Op;

/// 回执种类字节：1 挖掘、2 使用、3 拾取、4 背包、5 箱包、6 丢出（附件数 `u32`）、7 创造取物。
/// 挖掘附入包总件数（`u32`），使用附放置位置（3 个 `i32`），
/// 拾取附掉落编号（`u64`）与件数（`u32`），箱包附件数（`u32`），均为小端。
pub(crate) fn output(req: &Request, plans: &BasePlans) -> Vec<u8> {
    let gained: u32 = plans
        .player
        .iter()
        .flatten()
        .filter_map(|p| match &p.op {
            Op::Give { count, .. } => Some(*count),
            _ => None,
        })
        .fold(0, u32::saturating_add);
    let mut out = Vec::new();
    match req.action {
        Action::Break { .. } => {
            out.push(1);
            out.extend(gained.to_le_bytes());
        }
        Action::UseBlock { .. } => {
            out.push(2);
            let at = plans.terrain.as_ref().and_then(|t| t.sets.first());
            for v in at.map_or([0; 3], |(pos, _)| *pos) {
                out.extend(v.to_le_bytes());
            }
        }
        Action::Pickup { drop_id } => {
            out.push(3);
            out.extend(drop_id.to_le_bytes());
            out.extend(gained.to_le_bytes());
        }
        Action::Inv(_) => out.push(4),
        Action::Container { op, .. } => {
            out.push(5);
            out.extend(op.count.to_le_bytes());
        }
        Action::Palette { .. } => out.push(7),
        Action::Craft { dim, mode } => out.extend([8, dim, mode]),
        Action::Throw { count, .. } => {
            out.push(6);
            out.extend(count.to_le_bytes());
        }
    }
    out
}

/// 交接类别：拾取、拆除带内容的容器、箱包互转需先落盘再回复。
pub(crate) fn handoff(req: &Request, plans: &BasePlans) -> Option<HandoffKind> {
    match req.action {
        Action::Pickup { .. } => Some(HandoffKind::Pickup),
        Action::Break { .. } if plans.disposal.is_some() => Some(HandoffKind::BreakContainer),
        Action::Break { .. } => plans
            .containers
            .as_ref()
            .is_some_and(|p| !p.contents().is_empty())
            .then_some(HandoffKind::BreakContainer),
        Action::Container { .. } => Some(HandoffKind::ContainerTransfer),
        _ => None,
    }
}
