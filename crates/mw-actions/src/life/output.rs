//! 回执字节与交接类别，只由请求与计划决定，原号重试得到同样的字节。
//!
//! 首字节：11 开门（附下半格 3 个 `i32`）、12 睡觉（附是否跳夜 `u8`）、
//! 13 死亡（附状态 `u8`：0 空操作、1 已标记无遗物、2 已放遗物；再附箱位置 3 个 `i32` 与移入总件数 `u32`）、
//! 14 进食（附吃掉的件数 `u8`，恒为 1）、15 受伤与 16 推进（附是否死亡 `u8` 与死亡序号 `u64`）。均为小端。

use super::{DieMode, LifeAction, LifePlans, LifeRequest};
use crate::HandoffKind;

fn death(plans: &LifePlans) -> (u8, u64) {
    let d = plans.vitals.iter().find_map(|p| p.outcome.death);
    (u8::from(d.is_some()), d.map_or(0, |d| d.seq))
}

pub(crate) fn output(req: &LifeRequest, plans: &LifePlans) -> Vec<u8> {
    let mut out = Vec::new();
    match req.action {
        LifeAction::Door { lower } => {
            out.push(11);
            lower.iter().for_each(|v| out.extend(v.to_le_bytes()));
        }
        LifeAction::Sleep { .. } => {
            out.push(12);
            out.push(u8::from(!plans.env.is_empty()));
        }
        LifeAction::Die { .. } => {
            out.push(13);
            let relic = plans.relic();
            let state = match (plans.die.as_ref().map(|d| d.mode), relic) {
                (Some(DieMode::Noop) | None, _) => 0,
                (_, None) => 1,
                (_, Some(_)) => 2,
            };
            out.push(state);
            let pos = relic.map_or([0; 3], |r| r.pos);
            pos.iter().for_each(|v| out.extend(v.to_le_bytes()));
            out.extend(relic.map_or(0, |r| r.total()).to_le_bytes());
        }
        LifeAction::Eat { .. } => out.extend([14, 1]),
        LifeAction::Damage { .. } | LifeAction::Tick { .. } => {
            let tag = if matches!(req.action, LifeAction::Damage { .. }) {
                15
            } else {
                16
            };
            let (died, seq) = death(plans);
            out.extend([tag, died]);
            out.extend(seq.to_le_bytes());
        }
    }
    out
}

/// 放了遗物箱的死亡需先落盘再回复。
pub(crate) fn handoff(plans: &LifePlans) -> Option<HandoffKind> {
    plans.relic().map(|_| HandoffKind::Relic)
}
