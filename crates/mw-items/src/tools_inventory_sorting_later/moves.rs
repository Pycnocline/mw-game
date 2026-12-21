//! 批量移动键、拖拽均分与合并拾取、滚轮逐个移动。

use std::collections::BTreeMap;
use std::ops::Range;

use crate::inventory::Inventory;
use crate::item::{ItemRegistry, ItemStack};
use crate::transfer::{drag, Cursor};

/// 批量移动的方式。
#[derive(
    Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub enum MoveMode {
    /// 把与指定格同种的全部物品移到另一处。
    SameKind,
    /// 把全部物品移到另一处。
    All,
    /// 只移一个。
    One,
    /// 把与指定格同种的全部物品丢出。
    Drop,
}

/// 批量移动的结果。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MoveOutcome {
    /// 实际移进目标的件数。
    pub moved: u32,
    /// 丢出的物品，由调用方放进世界。
    pub dropped: Vec<ItemStack>,
}

/// 批量移动键的自定义绑定：动作到按键名，同一按键不能绑给两个动作。
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct MoveHotkeys {
    keys: BTreeMap<MoveMode, String>,
}

impl MoveHotkeys {
    /// 空绑定表（默认键位未给出，见分片 README）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 绑定按键；该键已绑给别的动作时拒绝并返回假。
    pub fn bind(&mut self, mode: MoveMode, key: &str) -> bool {
        if self.keys.iter().any(|(m, k)| *m != mode && k == key) {
            return false;
        }
        self.keys.insert(mode, key.to_owned());
        true
    }

    /// 解除某动作的绑定。
    pub fn unbind(&mut self, mode: MoveMode) {
        self.keys.remove(&mode);
    }

    /// 按键对应的动作。
    pub fn action(&self, key: &str) -> Option<MoveMode> {
        self.keys.iter().find(|(_, k)| *k == key).map(|(m, _)| *m)
    }
}

/// 按方式把 `from` 的 `index` 格相关物品移进 `to` 的范围（`Drop` 忽略 `to`）。
/// 已锁的源格不动，放不下的留在原格。
pub fn bulk_move(
    reg: &ItemRegistry,
    from: &mut Inventory,
    index: usize,
    to: &mut Inventory,
    range: Range<usize>,
    locked: &[usize],
    mode: MoveMode,
) -> MoveOutcome {
    let mut out = MoveOutcome::default();
    let Some(kind) = from.get(index) else {
        return out;
    };
    for i in 0..from.len() {
        let Some(s) = from.get(i) else { continue };
        let pick = match mode {
            MoveMode::All => true,
            MoveMode::One => i == index,
            _ => s.same_kind(&kind),
        };
        if !pick || locked.contains(&i) {
            continue;
        }
        if mode == MoveMode::Drop {
            from.set(i, None);
            out.dropped.push(s);
            continue;
        }
        let part = if mode == MoveMode::One {
            s.with_count(1)
        } else {
            s
        };
        let rest = to.insert_into(reg, part, range.clone());
        let left = rest.map_or(0, |r| r.count);
        out.moved += part.count - left;
        from.set(
            i,
            (s.count - part.count + left > 0).then(|| s.with_count(s.count - part.count + left)),
        );
    }
    out
}

/// 右键拖过多个格子：光标上的物品平均分进这些格子；已锁的格不接收。
pub fn drag_split(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    cells: &[usize],
    cursor: &mut Cursor,
    locked: &[usize],
) {
    let open: Vec<usize> = cells
        .iter()
        .copied()
        .filter(|i| !locked.contains(i))
        .collect();
    drag(reg, inv, &open, cursor, false);
}

/// 左键拖过同类物品：依次把路径上与光标同种的堆并入光标，凑到堆叠上限为止；
/// 光标为空时以路径上第一个有物品的格为准。已锁的格跳过。返回收进光标的件数。
pub fn drag_collect(
    reg: &ItemRegistry,
    inv: &mut Inventory,
    cells: &[usize],
    cursor: &mut Cursor,
    locked: &[usize],
) -> u32 {
    let mut got = 0;
    for &i in cells {
        if i >= inv.len() || locked.contains(&i) {
            continue;
        }
        let Some(s) = inv.get(i) else { continue };
        let held = cursor.0.unwrap_or_else(|| s.with_count(0));
        let max = reg.max_stack(held.item);
        if !s.same_kind(&held) || held.count >= max {
            continue;
        }
        if let Some(t) = inv.take_from(i, max - held.count) {
            got += t.count;
            cursor.0 = Some(held.with_count(held.count + t.count));
        }
    }
    got
}

/// 滚轮移动：悬停在 `from` 的 `index` 格，每个刻度移一个。`notches` 为正从 `from`
/// 往 `to` 移；为负则把 `to` 范围内第一个同种物品一个个移回 `from`。
/// 已锁格不动，目标放不下就停。返回实际移动的件数。
pub fn wheel_move(
    reg: &ItemRegistry,
    from: &mut Inventory,
    index: usize,
    to: &mut Inventory,
    range: Range<usize>,
    locked: &[usize],
    notches: i32,
) -> u32 {
    let Some(kind) = from.get(index) else {
        return 0;
    };
    let mut moved = 0;
    for _ in 0..notches.unsigned_abs() {
        if notches > 0 {
            if locked.contains(&index) || from.get(index).is_none_or(|s| !s.same_kind(&kind)) {
                break;
            }
            let one = kind.with_count(1);
            if to.insert_into(reg, one, range.clone()).is_some() {
                break;
            }
            from.take_from(index, 1);
        } else {
            let end = range.end.min(to.len());
            let Some(j) = (range.start.min(end)..end)
                .rev()
                .find(|&j| to.get(j).is_some_and(|s| s.same_kind(&kind)))
            else {
                break;
            };
            let one = kind.with_count(1);
            let free: Vec<usize> = (0..from.len()).filter(|i| !locked.contains(i)).collect();
            let fits = free.iter().any(|&i| {
                from.get(i)
                    .is_none_or(|s| s.same_kind(&kind) && s.count < reg.max_stack(s.item))
            });
            if !fits {
                break;
            }
            for &i in &free {
                if from.insert_into(reg, one, i..i + 1).is_none() {
                    break;
                }
            }
            to.take_from(j, 1);
        }
        moved += 1;
    }
    moved
}
