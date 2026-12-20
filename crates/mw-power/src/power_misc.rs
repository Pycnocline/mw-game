//! 杂项电力内容规则：读数牌、信息屏、带回差的阈值开关、二三级光伏板。
//!
//! 纯整数逻辑，不读世界也不读时钟。

use crate::types::Power;

/// 读数牌：贴在设备或线缆上，只显示 1 个读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReadoutPlate {
    reading: Option<(u32, u16)>,
}

impl ReadoutPlate {
    /// 新建一块没有选读数的牌。
    pub fn new() -> Self {
        Self { reading: None }
    }

    /// 选定对象 `object` 的读数 `reading`；重选会替换原来的，始终只有 1 个。
    pub fn select(&mut self, object: u32, reading: u16) {
        self.reading = Some((object, reading));
    }

    /// 当前显示的（对象，读数），没选时为 `None`。
    pub fn shown(&self) -> Option<(u32, u16)> {
        self.reading
    }
}

impl Default for ReadoutPlate {
    fn default() -> Self {
        Self::new()
    }
}

/// 信息屏：从基地对象列表里挑多个对象的多个读数，按挑选顺序显示。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct InfoScreen {
    rows: Vec<(u32, u16)>,
}

impl InfoScreen {
    /// 新建一块空屏。
    pub fn new() -> Self {
        Self::default()
    }

    /// 加一行（对象，读数）；已有同样一行时不重复加，返回是否新增。
    pub fn add(&mut self, object: u32, reading: u16) -> bool {
        if self.rows.contains(&(object, reading)) {
            return false;
        }
        self.rows.push((object, reading));
        true
    }

    /// 移除一行，返回是否存在。
    pub fn remove(&mut self, object: u32, reading: u16) -> bool {
        let before = self.rows.len();
        self.rows.retain(|&r| r != (object, reading));
        self.rows.len() != before
    }

    /// 按挑选顺序显示的全部行。
    pub fn rows(&self) -> &[(u32, u16)] {
        &self.rows
    }
}

/// 阈值开关的配置错误。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThresholdError {
    /// 下阈值高于上阈值。
    LowAboveHigh,
}

/// 阈值开关：读数高于上阈值时输出信号，低于下阈值时撤销，两者之间保持原状（回差）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ThresholdSwitch {
    low: i64,
    high: i64,
    on: bool,
}

impl ThresholdSwitch {
    /// 以下阈值 `low`、上阈值 `high` 建立开关，初始不输出；`low` 不得高于 `high`。
    pub fn new(low: i64, high: i64) -> Result<Self, ThresholdError> {
        if low > high {
            return Err(ThresholdError::LowAboveHigh);
        }
        Ok(Self {
            low,
            high,
            on: false,
        })
    }

    /// 送入一次读数并返回输出：严格高于上阈值置位，严格低于下阈值复位，其余保持。
    pub fn update(&mut self, reading: i64) -> bool {
        if reading > self.high {
            self.on = true;
        } else if reading < self.low {
            self.on = false;
        }
        self.on
    }

    /// 当前输出。
    pub fn output(&self) -> bool {
        self.on
    }
}

/// 合成高一级光伏板所需的低一级板数。
pub const PANELS_PER_UPGRADE: u32 = 4;

/// 光伏板峰值输出，单位/秒：二级 24、三级 96；其他 id 返回 `None`。
pub fn solar_peak(id: &str) -> Option<Power> {
    match id.strip_prefix("base:").unwrap_or(id) {
        "solar_panel_t2" => Some(24),
        "solar_panel_t3" => Some(96),
        _ => None,
    }
}
