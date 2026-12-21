//! 浮礁核心与礁核读数仪、首次登礁奖杯。

/// 浮礁主题。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    /// 晶礁。
    Crystal,
    /// 渣礁。
    Slag,
    /// 冻原礁。
    Tundra,
}

/// 由核心方块标识得到主题；未知返回 `None`。
pub fn theme_of(core: &str) -> Option<Theme> {
    match core {
        "base:reef_core_crystal" => Some(Theme::Crystal),
        "base:reef_core_slag" => Some(Theme::Slag),
        "base:reef_core_tundra" => Some(Theme::Tundra),
        _ => None,
    }
}

/// 核心不可破坏。
pub const CORE_BREAKABLE: bool = false;
/// 核心周围禁止放置大型设备的范围（格）。
pub const NO_LARGE_RADIUS: i64 = 4;

/// 核心周围 4 格内（水平与垂直切比雪夫距离）不可放置大型设备。
pub fn large_device_blocked(core: [i64; 3], at: [i64; 3]) -> bool {
    (0..3).all(|i| (core[i] - at[i]).abs() <= NO_LARGE_RADIUS)
}

/// 礁核读数仪显示的内容。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Gauge {
    /// 主题。
    pub theme: Theme,
    /// 浮礁半径。
    pub radius: u32,
    /// 特产清单。
    pub specialties: Vec<String>,
    /// 能量簇容量。
    pub cluster_capacity: u64,
    /// 能量簇每秒恢复。
    pub cluster_recovery_per_s: u64,
}

/// 组装读数；核心标识未知返回 `None`。
pub fn gauge(
    core: &str,
    radius: u32,
    specialties: Vec<String>,
    cluster_capacity: u64,
    cluster_recovery_per_s: u64,
) -> Option<Gauge> {
    Some(Gauge {
        theme: theme_of(core)?,
        radius,
        specialties,
        cluster_capacity,
        cluster_recovery_per_s,
    })
}

/// 首次登礁奖杯：抵达浮礁带并在礁上立起一台设备。
pub const fn first_reef_trophy(arrived: bool, device_placed_on_reef: bool) -> bool {
    arrived && device_placed_on_reef
}
