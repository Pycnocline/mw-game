//! 熟练度：2 至 5 级的奖励（槽 +1、效率 +10%、槽 +1、淬炼）与提示栏进度。

/// 熟练度最高级（说明列只给到 5 级的奖励）。
pub const MAX_LEVEL: u8 = 5;

/// 累计奖励。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Bonus {
    /// 额外改装槽数。
    pub extra_slots: u32,
    /// 效率加成百分比。
    pub efficiency_pct: u32,
    /// 是否可淬炼（5 级起，硬度等级 +1，仅一次）。
    pub temper: bool,
}

/// 到达 `level` 级时累计得到的奖励：2 级槽 +1，3 级效率 +10%，4 级槽 +1，5 级淬炼。
pub fn bonus_at(level: u8) -> Bonus {
    Bonus {
        extra_slots: u32::from(level >= 2) + u32::from(level >= 4),
        efficiency_pct: if level >= 3 { 10 } else { 0 },
        temper: level >= 5,
    }
}

/// 应用效率加成：`base * (100 + 加成) / 100`，向下取整。
pub fn apply_efficiency(base: u32, level: u8) -> u32 {
    base * (100 + bonus_at(level).efficiency_pct) / 100
}

/// 淬炼：5 级起且尚未淬炼过时硬度等级 +1。返回新的硬度等级与是否已淬炼。
pub fn temper(hardness: u32, level: u8, already: bool) -> (u32, bool) {
    if bonus_at(level).temper && !already {
        (hardness + 1, true)
    } else {
        (hardness, already)
    }
}

/// 提示栏的进度。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Progress {
    /// 当前等级（从 1 起，最高 [`MAX_LEVEL`]）。
    pub level: u8,
    /// 距下一级：（本级已积累, 本级所需）；已满级为 `None`。
    pub next: Option<(u64, u64)>,
}

impl Progress {
    /// 到下一级的完成百分比（向下取整）；已满级为 `None`。
    pub fn percent(&self) -> Option<u64> {
        self.next
            .map(|(into, need)| (into * 100).checked_div(need).unwrap_or(100))
    }
}

/// 由经验计算等级与进度。`thresholds[i]` 是到达 `i + 2` 级所需的累计经验（需递增，由调用方给出）。
pub fn progress(xp: u64, thresholds: &[u64]) -> Progress {
    let cap = thresholds.len().min(usize::from(MAX_LEVEL) - 1);
    let reached = thresholds[..cap].iter().filter(|&&t| xp >= t).count();
    let level = reached as u8 + 1;
    let next = (reached < cap).then(|| {
        let low = if reached == 0 {
            0
        } else {
            thresholds[reached - 1]
        };
        (xp - low, thresholds[reached] - low)
    });
    Progress { level, next }
}

/// 升级提示：等级提高时在屏幕边缘提示一次（返回新等级），不弹窗；没有升级返回 `None`。
pub fn level_up_notice(before: u8, after: u8) -> Option<u8> {
    (after > before).then_some(after)
}
