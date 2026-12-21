//! 全息镜：戴上后在空中只读显示所看容器的内容。

use std::collections::BTreeMap;

/// 全息镜不会开箱：恒为假，接线侧不得借此触发容器的打开事件。
pub const HOLO_OPENS_CONTAINER: bool = false;

/// 全息显示的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HoloView {
    /// 物品及件数，按物品标识字典序，同种合并。
    pub lines: Vec<(String, u32)>,
    /// 容器已上锁时为真：只显示物品种类，`lines` 的件数全为 0。
    pub kinds_only: bool,
}

/// 生成全息显示：没戴上返回 `None`；容器上锁时只给出物品种类，不给件数。
pub fn holo_view(worn: bool, contents: &[(&str, u32)], locked: bool) -> Option<HoloView> {
    if !worn {
        return None;
    }
    let mut sum: BTreeMap<&str, u32> = BTreeMap::new();
    for (k, n) in contents.iter().filter(|(_, n)| *n > 0) {
        let e = sum.entry(k).or_insert(0);
        *e = e.saturating_add(*n);
    }
    Some(HoloView {
        lines: sum
            .into_iter()
            .map(|(k, n)| (k.to_owned(), if locked { 0 } else { n }))
            .collect(),
        kinds_only: locked,
    })
}
