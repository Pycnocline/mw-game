//! 此刻该跟着哪个空间。

/// 空间怎样留住人。距离都从空间的地面算起，单位是格。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Hold {
    /// 有自己的重力范围，靠近就进入，例如大环。
    Field {
        /// 近于这个距离就进入。
        enter: f64,
        /// 远于这个距离才离开。应比进入远，站在边界上不会来回翻。
        leave: f64,
    },
    /// 踩上去才算，例如载具。从旁边开过不会把跳起来的人带走。
    Touch {
        /// 离开地面远于这个距离就回到外层。
        leave: f64,
    },
    /// 只会把人推开，踩上去也不跟着走，例如原地转的机件。
    Never,
}

/// 一个可选的空间。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate<Id> {
    /// 空间编号。
    pub id: Id,
    /// 离它的地面多远。
    pub distance: f64,
    /// 留人方式。
    pub hold: Hold,
    /// 重叠时大的优先。
    pub priority: i32,
    /// 这一步里脚是否落到了它的方块上。
    pub touched: bool,
}

/// 选出该跟着的空间，`None` 是外层世界。
///
/// 站稳时不换，别的空间扫过头顶也抢不走人。离地或飞行时才按下面的次序选：
///
/// 1. 脚刚落到某个空间的方块上，就跟它。
/// 2. 进入了优先级更高的重力范围，换过去。
/// 3. 还没远到要离开，留在原来的空间。
/// 4. 其余情况取已进入的重力范围里优先级最高、同级最近的一个。
///
/// 只选一个，不把几个方向相加：相反的两个加起来是零，人会悬空乱转。结果与候选次序无关。
#[must_use]
pub fn choose<Id: Copy + Ord>(
    current: Option<Id>,
    grounded: bool,
    candidates: &[Candidate<Id>],
) -> Option<Id> {
    let here = candidates.iter().find(|c| Some(c.id) == current);
    // 原来的空间没了（被拆或没加载）时不能算站稳。
    if grounded && (current.is_none() || here.is_some()) {
        return current;
    }
    if let Some(c) = best(
        candidates
            .iter()
            .filter(|c| c.touched && c.hold != Hold::Never),
    ) {
        return Some(c.id);
    }
    let entered = best(candidates.iter().filter(|c| match c.hold {
        Hold::Field { enter, .. } => c.distance < enter,
        Hold::Touch { .. } | Hold::Never => false,
    }));
    let stay = here.filter(|c| match c.hold {
        Hold::Field { leave, .. } | Hold::Touch { leave } => c.distance < leave,
        Hold::Never => false,
    });
    match (stay, entered) {
        (Some(s), Some(e)) if e.priority > s.priority => Some(e.id),
        (Some(s), _) => Some(s.id),
        (None, e) => e.map(|c| c.id),
    }
}

fn best<'a, Id: Copy + Ord + 'a>(
    candidates: impl Iterator<Item = &'a Candidate<Id>>,
) -> Option<&'a Candidate<Id>> {
    candidates.min_by(|a, b| {
        b.priority
            .cmp(&a.priority)
            .then(a.distance.total_cmp(&b.distance))
            .then(a.id.cmp(&b.id))
    })
}
