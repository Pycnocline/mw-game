//! 电力监控后期内容规则：电网计量表、报警灯与蜂鸣器、信号线、断电记录仪、
//! 手持信息屏、配置卡与线缆占用读数。
//!
//! 纯整数逻辑，不读世界也不读时钟；时间由调用方以游戏毫秒传入。

use crate::{Meter, Stat, Units, Window};
use mw_coord::Coord;

/// 断电记录仪保留的时长（毫秒），24 小时。
pub const RECORD_SPAN_MS: u64 = 86_400_000;

/// 电网计量表读数：当前通过功率与窗口累计、平均。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GridMeterReading {
    /// 最近一次通过功率（单位/秒）。
    pub last_power: Units,
    /// 窗口内累计（单位）。
    pub total_units: u64,
    /// 窗口内平均功率（毫单位/秒）。
    pub average_milli: u64,
}

/// 串在线路中的计量表：不改变通过功率，只记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridMeter {
    meter: Meter,
}

impl GridMeter {
    /// 新计量表。
    pub fn new() -> Self {
        Self::default()
    }
    /// 记录 `dt_ms` 毫秒内的通过功率，并原样返回它（串联不改变功率）。
    pub fn pass(&mut self, dt_ms: u64, power: Units) -> Units {
        self.meter.record(dt_ms, power);
        power
    }
    /// 按窗口读数。
    pub fn reading(&self, w: Window) -> GridMeterReading {
        let s: &Stat = &self.meter.stat;
        GridMeterReading {
            last_power: self.meter.last_power,
            total_units: s.total_units(w),
            average_milli: s.average_milli(w),
        }
    }
}

/// 报警器种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlarmKind {
    /// 报警灯：亮灯并显示原因。
    Lamp,
    /// 报警蜂鸣器：发声。
    Horn,
}

/// 由控制信号驱动的报警器；`reason` 只有灯会显示。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alarm {
    kind: AlarmKind,
    active: bool,
    reason: Option<String>,
}

impl Alarm {
    /// 新报警器，初始不报警。
    pub fn new(kind: AlarmKind) -> Self {
        Self {
            kind,
            active: false,
            reason: None,
        }
    }
    /// 更新控制信号；`reason` 为等待原因或越限描述，信号消失时清空。
    pub fn update(&mut self, signal_on: bool, reason: Option<&str>) {
        self.active = signal_on;
        self.reason = signal_on.then(|| reason.unwrap_or_default().to_owned());
    }
    /// 是否亮灯（仅灯有效）。
    pub fn lit(&self) -> bool {
        self.kind == AlarmKind::Lamp && self.active
    }
    /// 是否发声（仅蜂鸣器有效）。
    pub fn sounding(&self) -> bool {
        self.kind == AlarmKind::Horn && self.active
    }
    /// 灯上显示的原因；蜂鸣器没有显示。
    pub fn shown_reason(&self) -> Option<&str> {
        (self.kind == AlarmKind::Lamp)
            .then_some(self.reason.as_deref())
            .flatten()
    }
}

/// 信号线：把阈值开关的信号原样送到被控设备（具体制式在逻辑与控制篇）。
pub fn signal_carry(signal_on: bool) -> bool {
    signal_on
}

/// 暂停或断电的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OutageReason {
    /// 设备暂停（电力不足以开工或续跑）。
    Paused,
    /// 电网断电。
    Blackout,
}

/// 一条断电记录：时间、位置、原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OutageEvent {
    /// 发生时的游戏毫秒。
    pub at_ms: u64,
    /// 世界位置。
    pub pos: [Coord; 3],
    /// 原因。
    pub reason: OutageReason,
}

/// 断电记录仪：保留近 24 小时的事件，年龄不足 24 小时的才算（正好 24 小时即丢弃）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OutageRecorder {
    events: Vec<OutageEvent>,
}

impl OutageRecorder {
    /// 新记录仪。
    pub fn new() -> Self {
        Self::default()
    }
    /// 追加一条记录，并按 `ev.at_ms` 丢弃过期的旧记录。
    pub fn record(&mut self, ev: OutageEvent) {
        self.events.push(ev);
        self.prune(ev.at_ms);
    }
    /// 丢弃在 `now_ms` 时已满 24 小时的记录。
    pub fn prune(&mut self, now_ms: u64) {
        self.events
            .retain(|e| now_ms.saturating_sub(e.at_ms) < RECORD_SPAN_MS);
    }
    /// `now_ms` 时可见的记录，最新的在前。
    pub fn view(&self, now_ms: u64) -> Vec<OutageEvent> {
        let mut v: Vec<OutageEvent> = self
            .events
            .iter()
            .filter(|e| now_ms.saturating_sub(e.at_ms) < RECORD_SPAN_MS)
            .copied()
            .collect();
        v.sort_by_key(|e| std::cmp::Reverse(e.at_ms));
        v
    }
    /// 界面点第 `index` 条（按 [`Self::view`] 的顺序）时要在世界里标出的位置。
    pub fn locate(&self, now_ms: u64, index: usize) -> Option<[Coord; 3]> {
        self.view(now_ms).get(index).map(|e| e.pos)
    }
}

/// 一台设备可被配置卡复制的配置。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeviceConfig {
    /// 阈值（上阈值，下阈值）。
    pub threshold: Option<(i64, i64)>,
    /// 出力优先级。
    pub priority: Option<u8>,
    /// 屏幕布局：读数编号列表。
    pub layout: Option<Vec<u32>>,
}

/// 配置卡：从一台设备复制阈值、优先级、屏幕布局，再批量粘贴到别的设备。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ConfigCard {
    saved: DeviceConfig,
}

impl ConfigCard {
    /// 复制源设备配置。
    pub fn copy_from(&mut self, source: &DeviceConfig) {
        self.saved = source.clone();
    }
    /// 粘贴到目标：卡里有的项覆盖目标，卡里没有的项保持目标原值。
    pub fn paste_to(&self, target: &mut DeviceConfig) {
        if self.saved.threshold.is_some() {
            target.threshold = self.saved.threshold;
        }
        if self.saved.priority.is_some() {
            target.priority = self.saved.priority;
        }
        if self.saved.layout.is_some() {
            target.layout.clone_from(&self.saved.layout);
        }
    }
}

/// 手持信息屏操作被拒的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScreenError {
    /// 手持信息屏只读，不可操作。
    ReadOnly,
}

/// 手持信息屏：绑定一块信息屏的布局，离开基地也只读查看。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HandheldScreen {
    layout: Vec<u32>,
}

impl HandheldScreen {
    /// 绑定信息屏布局（读数编号列表）。
    pub fn bind(layout: &[u32]) -> Self {
        Self {
            layout: layout.to_vec(),
        }
    }
    /// 按布局顺序取读数；没有读到的编号跳过。
    pub fn view(&self, readings: &[(u32, i64)]) -> Vec<(u32, i64)> {
        self.layout
            .iter()
            .filter_map(|id| readings.iter().find(|(k, _)| k == id).copied())
            .collect()
    }
    /// 任何操作都被拒绝。
    pub fn operate(&self) -> Result<(), ScreenError> {
        Err(ScreenError::ReadOnly)
    }
}

/// 线缆占用千分比：通过功率占容量，向下取整，容量为 0 时为 0，可超过 1000 表示过载。
pub fn occupancy_permille(flow: Units, capacity: Units) -> u64 {
    if capacity == 0 {
        0
    } else {
        (u128::from(flow) * 1000 / u128::from(capacity)).min(u128::from(u64::MAX)) as u64
    }
}
