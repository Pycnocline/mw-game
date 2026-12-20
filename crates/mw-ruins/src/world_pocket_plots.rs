//! 试验地块内容组（world-pocket-plots）：64 × 64 × 64 地块的边界、平地层与空域标记，
//! 进门能级、虚拟电源、出口过滤提示、产能报告和蓝图的导出与放置。全程整数。
//! 虚拟物料隔离、寄存柜与生产记录在 `mw-gates` 的 `pocket` 模块。

/// 试验地块边长（方块数）。
pub const PLOT_SIZE: i64 = 64;
/// 进入试验地块所需的最低能级。
pub const DOOR_LEVEL: u8 = 1;

/// 地块内某个位置的方块类别。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlotBlock {
    /// 平地层（`base:plot_floor`）。
    Floor,
    /// 包围地块的不可破坏边界（`base:plot_boundary`）。
    Boundary,
    /// 空地块的底面标记（`base:void_fill`），不可交互。
    VoidFill,
    /// 可建造的空位。
    Open,
}

/// 进门能级判定：能级 1 起可以通过地块门。
pub const fn door_allows(level: u8) -> bool {
    level >= DOOR_LEVEL
}

/// 地块位置的方块类别。`min` 是地块可用空间的最小角，`floor_layers` 为 0 表示空地块。
/// 边界是包住 64 × 64 × 64 可用空间的一圈外壳，不占用可用空间；壳外返回 `None`。
/// 平地层从底面向上 `floor_layers` 层（最多 64 层）；空地块的底面放空域标记。
pub fn plot_block_at(min: [i64; 3], floor_layers: u8, pos: [i64; 3]) -> Option<PlotBlock> {
    let rel = [pos[0] - min[0], pos[1] - min[1], pos[2] - min[2]];
    if rel.iter().any(|&r| !(-1..=PLOT_SIZE).contains(&r)) {
        return None;
    }
    if rel.iter().any(|&r| r == -1 || r == PLOT_SIZE) {
        return Some(PlotBlock::Boundary);
    }
    let layers = i64::from(floor_layers).min(PLOT_SIZE);
    Some(match rel[1] {
        y if y < layers => PlotBlock::Floor,
        0 if layers == 0 => PlotBlock::VoidFill,
        _ => PlotBlock::Open,
    })
}

/// 虚拟电源：设定的供电等级与可用功率，用来模拟不同电网。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VirtualPower {
    /// 供电等级。
    pub level: u8,
    /// 可用功率。
    pub available: u64,
}

impl VirtualPower {
    /// 峰值功率不超过可用功率时返回 `Ok`，否则返回缺口。
    pub fn supply(&self, peak: u64) -> Result<(), u64> {
        peak.checked_sub(self.available)
            .filter(|d| *d > 0)
            .map_or(Ok(()), Err)
    }
}

/// 出口过滤的提示：列出被移除的虚拟物品；没有虚拟物品时返回 `None`。
pub fn exit_notice(removed: &[(&str, u32)]) -> Option<String> {
    let parts: Vec<_> = removed
        .iter()
        .filter(|(_, n)| *n > 0)
        .map(|(item, n)| format!("{item} ×{n}"))
        .collect();
    (!parts.is_empty()).then(|| format!("已移除虚拟物品：{}", parts.join("，")))
}

/// 地块内订单的输入：件数、每批件数、每批秒数、工位数与每工位功率。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OrderSpec {
    /// 订单总件数。
    pub items: u32,
    /// 每批件数。
    pub batch: u32,
    /// 每批耗时（秒）。
    pub batch_secs: u32,
    /// 并行工位数。
    pub stations: u32,
    /// 每个工位工作时的功率。
    pub power_per_station: u32,
}

/// 产能报告面板的四项数值。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Report {
    /// 首批交付时刻（秒）。
    pub first_secs: u64,
    /// 整单交付时刻（秒）。
    pub total_secs: u64,
    /// 峰值功率。
    pub peak_power: u64,
    /// 总能耗（功率 × 秒）。
    pub energy: u64,
}

/// 产能报告：批数向上取整，尾批同样耗满一批时间；工位同时开工，按轮次推进。
/// 参数为 0 或溢出时返回 `None`。
pub fn report(s: &OrderSpec) -> Option<Report> {
    if s.items == 0 || s.batch == 0 || s.batch_secs == 0 || s.stations == 0 {
        return None;
    }
    let batches = u64::from(s.items.div_ceil(s.batch));
    let (secs, power) = (u64::from(s.batch_secs), u64::from(s.power_per_station));
    Some(Report {
        first_secs: secs,
        total_secs: batches.div_ceil(u64::from(s.stations)).checked_mul(secs)?,
        peak_power: batches.min(u64::from(s.stations)).checked_mul(power)?,
        energy: batches.checked_mul(power)?.checked_mul(secs)?,
    })
}

/// 蓝图里的一个设备：相对地块最小角的位置与方块标识。
pub type BlueprintCell = ([i64; 3], String);

/// 导出蓝图：只收地块可用空间内的设备，换成相对坐标并按坐标升序排列。
pub fn export_blueprint(min: [i64; 3], placed: &[([i64; 3], &str)]) -> Vec<BlueprintCell> {
    let mut cells: Vec<_> = placed
        .iter()
        .filter(|(p, _)| (0..3).all(|i| (0..PLOT_SIZE).contains(&(p[i] - min[i]))))
        .map(|(p, id)| {
            (
                [p[0] - min[0], p[1] - min[1], p[2] - min[2]],
                (*id).to_owned(),
            )
        })
        .collect();
    cells.sort();
    cells.dedup_by(|a, b| a.0 == b.0);
    cells
}

/// 在主世界按蓝图放置：把相对坐标平移到 `origin`，由调用方消耗真实材料。
pub fn place_blueprint(origin: [i64; 3], cells: &[BlueprintCell]) -> Vec<([i64; 3], String)> {
    cells
        .iter()
        .map(|(r, id)| {
            (
                [origin[0] + r[0], origin[1] + r[1], origin[2] + r[2]],
                id.clone(),
            )
        })
        .collect()
}
