//! 光标点选箱格：与 `mw_items::transfer::click_left/click_right` 同一套规则，
//! 但作用在稳定物品键上，宿主无关。结果是箱格与光标各自的“原内容、新内容”。

use mw_runtime::action::{Reject, ResKey};

/// 一堆物品：稳定键加件数。
pub(crate) type Stack = Option<(ResKey, u32)>;

/// 一次点选的结果：箱格和光标各自由 `from` 变成 `to`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Click {
    pub slot_from: Stack,
    pub slot_to: Stack,
    pub cur_from: Stack,
    pub cur_to: Stack,
}

/// 点选方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Button {
    Left,
    Right,
    /// 从光标放下指定件数（拖放分配用）。
    Place(u32),
}

const NOOP: Reject = Reject::Invalid("点选没有变化");

fn done(slot: Stack, cur: Stack, to_slot: Stack, to_cur: Stack) -> Result<Click, Reject> {
    if slot == to_slot && cur == to_cur {
        return Err(NOOP);
    }
    Ok(Click {
        slot_from: slot,
        slot_to: to_slot,
        cur_from: cur,
        cur_to: to_cur,
    })
}

fn some(key: &ResKey, n: u32) -> Stack {
    (n > 0).then(|| (key.clone(), n))
}

/// 计算点选结果。`cap` 给物品的单格堆叠上限，也是光标一次能拿起的上限；
/// `slot_cap` 是这个箱格的容量覆盖值（抽屉柜），`None` 时箱格容量就是 `cap`。
pub(crate) fn click(
    slot: &Stack,
    cur: &Stack,
    button: Button,
    cap: &dyn Fn(&ResKey) -> Result<u32, Reject>,
    slot_cap: Option<u32>,
) -> Result<Click, Reject> {
    let (slot, cur) = (slot.clone(), cur.clone());
    let room = |k: &ResKey| -> Result<u32, Reject> { slot_cap.map_or_else(|| cap(k), Ok) };
    match (button, &cur, &slot) {
        (Button::Left, None, None) | (Button::Right, None, None) => Err(NOOP),
        (Button::Left, c, Some((sk, sn))) if *sn > room(sk)? => {
            // 旧箱里超限的堆：空手时每次只取一格合法数量，否则不动。
            if c.is_some() {
                return Err(NOOP);
            }
            let top = cap(sk)?;
            done(slot.clone(), cur, some(sk, sn - top), some(sk, top))
        }
        (Button::Left, None, Some((sk, sn))) => {
            let take = (*sn).min(cap(sk)?);
            done(slot.clone(), cur, some(sk, sn - take), some(sk, take))
        }
        (Button::Left, Some(c), None) => done(slot, cur.clone(), Some(c.clone()), None),
        (Button::Left, Some((ck, cn)), Some((sk, sn))) if ck == sk => {
            let moved = room(sk)?.saturating_sub(*sn).min(*cn);
            done(
                slot.clone(),
                cur.clone(),
                some(sk, sn + moved),
                some(ck, cn - moved),
            )
        }
        (Button::Right, Some(_), Some((sk, sn))) if *sn > room(sk)? => Err(NOOP),
        // 大容量格里超过一个堆叠的东西不能整堆换到光标上。
        (Button::Left, Some(c), Some(s)) | (Button::Right, Some(c), Some(s))
            if c.0 != s.0 && s.1 > cap(&s.0)? =>
        {
            Err(NOOP)
        }
        (Button::Left, Some(c), Some(s)) | (Button::Right, Some(c), Some(s)) if c.0 != s.0 => {
            done(slot.clone(), cur.clone(), Some(c.clone()), Some(s.clone()))
        }
        (Button::Right, None, Some((sk, sn))) => {
            let take = sn.div_ceil(2).min(cap(sk)?);
            done(slot.clone(), cur, some(sk, sn - take), some(sk, take))
        }
        (Button::Right, Some((ck, cn)), None) => {
            done(slot, cur.clone(), Some((ck.clone(), 1)), some(ck, cn - 1))
        }
        (Button::Right, Some((ck, cn)), Some((sk, sn))) if ck == sk => {
            if *sn >= room(sk)? {
                return Err(NOOP);
            }
            done(
                slot.clone(),
                cur.clone(),
                some(sk, sn + 1),
                some(ck, cn - 1),
            )
        }
        (Button::Place(n), Some((ck, cn)), s) => {
            if n == 0 || n > *cn {
                return Err(Reject::Invalid("放下件数无效"));
            }
            let have = match s {
                None => 0,
                Some((sk, sn)) if sk == ck => *sn,
                Some(_) => return Err(NOOP),
            };
            if have + n > room(ck)? {
                return Err(Reject::NoSpace {
                    key: ck.clone(),
                    short: have + n - room(ck)?,
                });
            }
            done(
                slot.clone(),
                cur.clone(),
                Some((ck.clone(), have + n)),
                some(ck, cn - n),
            )
        }
        (Button::Place(_), None, _) => Err(Reject::Missing),
        _ => Err(NOOP),
    }
}
