//! 意图转计划：读视图把请求整理成域内计划，并给出目标坐标与预期修订。

use crate::{furnace, ContainersRead, Intent, Kind, Plan, MAX_SLOTS};
use mw_runtime::action::{Reject, ResKey};

pub(crate) fn plan_of(
    view: &dyn ContainersRead,
    intent: &Intent,
) -> Result<(Plan, [i32; 3], Option<u64>), Reject> {
    Ok(match intent {
        Intent::Create { pos, slots, kind } => {
            if !(1..=MAX_SLOTS).contains(slots) {
                return Err(Reject::Invalid("格数须在 1 至 1024 之间"));
            }
            let furnace = *kind == Kind::Furnace;
            if furnace && *slots as usize != furnace::FURNACE_SLOTS {
                return Err(Reject::Invalid("熔炉固定四格"));
            }
            let plan = Plan::Create {
                pos: *pos,
                slots: *slots,
                furnace,
            };
            (plan, *pos, None)
        }
        Intent::Clear { pos, expect } => {
            let contents = view
                .chest(*pos)
                .map(|c| c.keyed())
                .unwrap_or_default()
                .into_iter()
                .enumerate()
                .filter_map(|(i, s)| s.map(|(k, n)| (i as u32, k, n)))
                .collect();
            (
                Plan::Clear {
                    pos: *pos,
                    contents,
                },
                *pos,
                *expect,
            )
        }
        Intent::Transfer {
            pos,
            slot,
            count,
            dir,
            key,
            expect,
        } => {
            let plan = Plan::Transfer {
                pos: *pos,
                slot: *slot,
                count: *count,
                dir: *dir,
                key: ResKey::new(key.item.clone(), key.data.clone()),
            };
            (plan, *pos, *expect)
        }
        Intent::Swap {
            pos,
            slot,
            from,
            to,
            expect,
        } => {
            let norm = |s: &Option<(ResKey, u32)>| {
                s.as_ref()
                    .map(|(k, n)| (ResKey::new(k.item.clone(), k.data.clone()), *n))
            };
            let plan = Plan::Swap {
                pos: *pos,
                slot: *slot,
                from: norm(from),
                to: norm(to),
            };
            (plan, *pos, *expect)
        }
        Intent::Put {
            pos,
            stacks,
            expect,
        } => {
            let norm = |(k, n): &(ResKey, u32)| (ResKey::new(k.item.clone(), k.data.clone()), *n);
            let plan = Plan::Put {
                pos: *pos,
                stacks: stacks.iter().map(norm).collect(),
            };
            (plan, *pos, *expect)
        }
    })
}
