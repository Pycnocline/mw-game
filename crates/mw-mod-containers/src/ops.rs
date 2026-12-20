//! 槽位上的纯操作：转移与放入。只改传入的槽位镜像，失败时调用方丢弃镜像。

use crate::{Dir, Slot};
use mw_runtime::action::{Reject, ResKey};

/// 取单格上限。物品未登记返回 `None`。
pub(crate) type Limit<'a> = &'a dyn Fn(&ResKey) -> Option<u32>;

fn limit(limit: Limit<'_>, key: &ResKey) -> Result<u32, Reject> {
    limit(key).ok_or(Reject::Invalid("物品未登记"))
}

/// 容器一侧的转移：`ToPlayer` 从槽里取出 `count` 件，`FromPlayer` 向槽里放入 `count` 件。
/// 数量必须整份成功，没有“取多少算多少”。
pub(crate) fn transfer(
    img: &mut [Slot],
    slot: u32,
    count: u32,
    dir: Dir,
    key: &ResKey,
    max: Limit<'_>,
) -> Result<(), Reject> {
    if count == 0 {
        return Err(Reject::Invalid("数量须为正"));
    }
    let cell = img
        .get_mut(slot as usize)
        .ok_or(Reject::Invalid("槽位越界"))?;
    match dir {
        Dir::ToPlayer => {
            let Some((have_key, have)) = cell.as_mut() else {
                return Err(Reject::Invalid("槽为空"));
            };
            if have_key != key {
                return Err(Reject::Invalid("槽内物品不符"));
            }
            if count > *have {
                return Err(Reject::Invalid("数量超过槽内数量"));
            }
            *have -= count;
            if *have == 0 {
                *cell = None;
            }
        }
        Dir::FromPlayer => {
            let top = limit(max, key)?;
            match cell {
                Some((have_key, have)) if have_key == key => {
                    let room = top.saturating_sub(*have);
                    if count > room {
                        return Err(Reject::NoSpace {
                            key: key.clone(),
                            short: count - room,
                        });
                    }
                    *have += count;
                }
                Some(_) => {
                    return Err(Reject::NoSpace {
                        key: key.clone(),
                        short: count,
                    })
                }
                None => {
                    if count > top {
                        return Err(Reject::NoSpace {
                            key: key.clone(),
                            short: count - top,
                        });
                    }
                    *cell = Some((key.clone(), count));
                }
            }
        }
    }
    Ok(())
}

/// 一格内容由 `from` 换成 `to`：现有内容必须等于 `from`，`to` 不得超过单格上限
/// （旧箱里超限的格子只许变少，不许变多）。
pub(crate) fn swap(
    img: &mut [Slot],
    slot: u32,
    from: &Slot,
    to: &Slot,
    max: Limit<'_>,
) -> Result<(), Reject> {
    let cell = img
        .get_mut(slot as usize)
        .ok_or(Reject::Invalid("槽位越界"))?;
    if cell != from {
        return Err(Reject::Conflict);
    }
    if let Some((key, n)) = to {
        if *n == 0 {
            return Err(Reject::Invalid("数量须为正"));
        }
        let top = limit(max, key)?;
        let was = from
            .as_ref()
            .filter(|(k, _)| k == key)
            .map_or(0, |(_, n)| *n);
        if *n > top && *n > was {
            return Err(Reject::NoSpace {
                key: key.clone(),
                short: *n - top.max(was),
            });
        }
    }
    *cell = to.clone();
    Ok(())
}

/// 把一批物品放进容器：先补同种未满格，再填空格。放不下返回缺口，调用方丢弃镜像。
/// 旧箱里超出上限的格子不再接收，也不被截断。
pub(crate) fn put(
    img: &mut [Slot],
    stacks: &[(ResKey, u32)],
    max: Limit<'_>,
) -> Result<(), Reject> {
    for (key, n) in stacks {
        if *n == 0 {
            return Err(Reject::Invalid("数量须为正"));
        }
        let top = limit(max, key)?;
        let mut left = *n;
        for (have_key, have) in img.iter_mut().flatten() {
            if left > 0 && have_key == key {
                let add = left.min(top.saturating_sub(*have));
                *have += add;
                left -= add;
            }
        }
        for cell in img.iter_mut().filter(|c| c.is_none()) {
            if left == 0 {
                break;
            }
            let add = left.min(top);
            *cell = Some((key.clone(), add));
            left -= add;
        }
        if left > 0 {
            return Err(Reject::NoSpace {
                key: key.clone(),
                short: left,
            });
        }
    }
    Ok(())
}
