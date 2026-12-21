//! 背包变体：工作台背包、联线背包、背包命名、背包外观与拒收过滤。

/// 工作台背包的格数。
pub const WORKBENCH_PACK_SLOTS: usize = 18;
/// 工作台背包内置手工台的边长（3×3）。
pub const WORKBENCH_PACK_GRID: usize = 3;
/// 背包外观可选的布面花纹数。
pub const PACK_PATTERNS: u8 = 3;
/// 染色属性的颜色数（`base:tint_{color8}` 的八种颜色）。
pub const TINT_COLORS: u8 = 8;

/// 工作台背包是否可以放置成箱子：不能。
pub fn workbench_pack_placeable() -> bool {
    false
}

/// 工作台背包打开即可合成：只要背包处于打开状态就允许使用内置 3×3 手工台。
pub fn workbench_pack_can_craft(open: bool) -> bool {
    open
}

/// 联线背包的界面状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkedState {
    /// 在联网存储覆盖范围内，可以打开并读写绑定分区。
    Open,
    /// 离开覆盖范围，界面灰掉，不能存取。
    Grayed,
}

/// 联线背包的状态：只有在联网存储覆盖范围内才可打开。
pub fn linked_pack_state(in_coverage: bool) -> LinkedState {
    if in_coverage {
        LinkedState::Open
    } else {
        LinkedState::Grayed
    }
}

/// 联线背包读写仓库分区的许可：覆盖范围内且分区编号等于绑定分区。
pub fn linked_pack_may_access(in_coverage: bool, bound: u32, partition: u32) -> bool {
    linked_pack_state(in_coverage) == LinkedState::Open && bound == partition
}

/// 背包命名：去掉首尾空白后为空则视为未命名（`None`），否则返回显示在提示栏的名字。
pub fn pack_name(raw: &str) -> Option<String> {
    let t = raw.trim();
    (!t.is_empty()).then(|| t.to_owned())
}

/// 背包外观：染色沿用 `base:tint_{color8}` 属性，外加一种布面花纹，不单列物品。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PackSkin {
    tint: Option<u8>,
    pattern: u8,
}

impl PackSkin {
    /// 创建外观；颜色序号需小于 [`TINT_COLORS`]，花纹序号需小于 [`PACK_PATTERNS`]，否则返回 `None`。
    pub fn new(tint: Option<u8>, pattern: u8) -> Option<Self> {
        if tint.is_some_and(|t| t >= TINT_COLORS) || pattern >= PACK_PATTERNS {
            return None;
        }
        Some(Self { tint, pattern })
    }

    /// 染色属性的键，例如颜色 3 给出 `base:tint_3`；未染色为 `None`。
    pub fn tint_key(&self) -> Option<String> {
        self.tint.map(|t| format!("base:tint_{t}"))
    }

    /// 花纹序号。
    pub fn pattern(&self) -> u8 {
        self.pattern
    }
}

/// 拒收过滤：背包满且物品在名单里时不再拾取，物品留在原地（返回 `false`，绝不销毁）；
/// 背包未满时一律照常拾取。
pub fn should_pick_up<T: PartialEq>(pack_full: bool, filter: &[T], item: &T) -> bool {
    !(pack_full && filter.contains(item))
}
