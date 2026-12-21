//! 设备类规则：合并、投料、资料机、水罐、共享箱、谐场核、中继、定时臂、搬迁、复制。

use crate::{Essence, Spectrum, Zone};

/// 合并台一次消耗的韧与汽。
pub const MERGE_COST: u32 = 20;
/// 析谐炉投料格数。
pub const FEED_SLOTS: usize = 9;
/// 资料机每次需要的已登记同种物品数。
pub const PRESS_ITEMS: u32 = 8;
/// 每种物品至多补录次数。
pub const MAX_SUPPLEMENTS: u8 = 2;
/// 恒流水罐每秒出水毫升数。
pub const WATER_ML_PER_S: u64 = 100;
/// 每区至多生效的恒流水罐数。
pub const WATER_MAX_PER_ZONE: u32 = 4;
/// 同频码共享的箱数上限。
pub const VAULT_MAX_BOXES: u32 = 4;
/// 共享库存的格数。
pub const VAULT_SLOTS: u32 = 27;
/// 每个谐场核增加的谐场上限。
pub const CORE_CAP: u64 = 500;
/// 每个谐场核增加的恢复。
pub const CORE_REGEN: u64 = 3;
/// 每区至多生效的谐场核数。
pub const CORE_MAX_PER_ZONE: u32 = 2;
/// 中继口绑定的格距上限。
pub const RELAY_RANGE: u32 = 16;
/// 每台设备至多被绑定的中继口数。
pub const RELAY_MAX_PER_DEVICE: u32 = 2;
/// 复制舱每件耗时。
pub const REPLICATE_MS: u64 = 6_000;
/// 复制舱每秒耗能。
pub const REPLICATE_POWER: u64 = 20;

/// 合并结果的错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MiscError {
    /// 两件装备部位不同。
    SlotMismatch,
    /// 装备已带合并标记。
    AlreadyMerged,
    /// 材料不足，附缺口。
    Short(u32),
    /// 超出数量或距离上限。
    OverLimit,
    /// 条件不满足。
    Refused,
}

/// 合并两件同部位装备：各自不得已合并；耗韧 20、汽 20，不足不扣。成功返回带标记的新装备部位。
pub fn merge_gear(
    slot_a: &str,
    merged_a: bool,
    slot_b: &str,
    merged_b: bool,
    supply: &mut Spectrum,
) -> Result<String, MiscError> {
    if slot_a != slot_b {
        return Err(MiscError::SlotMismatch);
    }
    if merged_a || merged_b {
        return Err(MiscError::AlreadyMerged);
    }
    let short = |e: Essence| MERGE_COST.saturating_sub(supply[e]);
    let gap = short(Essence::Tough).max(short(Essence::Steam));
    if gap > 0 {
        return Err(MiscError::Short(gap));
    }
    supply[Essence::Tough] -= MERGE_COST;
    supply[Essence::Steam] -= MERGE_COST;
    Ok(slot_a.to_owned())
}

/// 投料模式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FeedMode {
    /// 顺序：当前格不能投就等。
    Sequential,
    /// 跳过：当前格不能投就换下一个能投的格。
    Skip,
}

/// 选下一个投料格。`ready[i]` 为该格有料且能放进炉子；`cursor` 为顺序指针。
pub fn pick_slot(mode: FeedMode, cursor: usize, ready: &[bool; FEED_SLOTS]) -> Option<usize> {
    match mode {
        FeedMode::Sequential => ready[cursor % FEED_SLOTS].then_some(cursor % FEED_SLOTS),
        FeedMode::Skip => (0..FEED_SLOTS)
            .map(|k| (cursor + k) % FEED_SLOTS)
            .find(|&i| ready[i]),
    }
}

/// 投料格过滤器：无过滤器放行一切，有白名单只放行名单内物品。
pub fn filter_allows(whitelist: Option<&[&str]>, item: &str) -> bool {
    whitelist.is_none_or(|w| w.contains(&item))
}

/// 资料机：8 件已登记同种物品换 1 份补录样本，每种物品至多补录 2 次。
/// 返回消耗的物品数；`done` 为该物品已补录次数，成功后加一。
pub fn press_sample(registered: u32, done: &mut u8) -> Result<u32, MiscError> {
    if *done >= MAX_SUPPLEMENTS {
        return Err(MiscError::OverLimit);
    }
    if registered < PRESS_ITEMS {
        return Err(MiscError::Short(PRESS_ITEMS - registered));
    }
    *done += 1;
    Ok(PRESS_ITEMS)
}

/// 一区内 `placed` 个恒流水罐在 `dt_ms` 内的出水毫升数：至多 4 个生效，不耗能。
pub fn water_ml(placed: u32, dt_ms: u64) -> u64 {
    u64::from(placed.min(WATER_MAX_PER_ZONE)) * WATER_ML_PER_S * dt_ms / 1000
}

/// 同区同频码已有 `existing` 个箱时，新箱能否加入共享；共享的库存固定 27 格。
pub fn vault_joins(existing: u32) -> bool {
    existing < VAULT_MAX_BOXES
}

/// 放置 `n` 个谐场核后的谐场：每个 +500 上限、+3 恢复，每区至多 2 个生效。
pub fn zone_with_cores(base_cap: u64, base_regen: u64, n: u32) -> Zone {
    let k = u64::from(n.min(CORE_MAX_PER_ZONE));
    Zone::new(base_cap + CORE_CAP * k, base_regen + CORE_REGEN * k)
}

/// 谐场核只能放在专用底座上。
pub fn can_place_core(on_cap: bool) -> bool {
    on_cap
}

/// 中继口绑定检查：同区、距离不超过 16 格、目标设备已被绑定数少于 2。
pub fn relay_bind(same_zone: bool, dist: u32, bound: &mut u32) -> Result<(), MiscError> {
    if !same_zone || dist > RELAY_RANGE {
        return Err(MiscError::Refused);
    }
    if *bound >= RELAY_MAX_PER_DEVICE {
        return Err(MiscError::OverLimit);
    }
    *bound += 1;
    Ok(())
}

/// 中继绑定器：先选设备面，再选中继口配对。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Binder {
    face: Option<(u32, u8)>,
}
impl Binder {
    /// 选定设备与面。
    pub fn select(&mut self, device: u32, face: u8) {
        self.face = Some((device, face));
    }
    /// 与中继口配对，返回（设备，面，中继口）；未选面则拒绝，配对后清空选择。
    pub fn pair(&mut self, port: u32) -> Result<(u32, u8, u32), MiscError> {
        let (d, f) = self.face.take().ok_or(MiscError::Refused)?;
        Ok((d, f, port))
    }
}

/// 定时操作臂：每隔固定间隔执行一次设备声明的动作，余量保留给下次调用。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TimedArm {
    interval_ms: u64,
    carry_ms: u64,
}
impl TimedArm {
    /// 间隔为 0 无效。
    pub fn new(interval_ms: u64) -> Option<Self> {
        (interval_ms > 0).then_some(Self {
            interval_ms,
            carry_ms: 0,
        })
    }
    /// 推进 `dt_ms`，返回期间触发的次数；切分时间的方式不影响总次数。
    pub fn step(&mut self, dt_ms: u64) -> u64 {
        let total = self.carry_ms + dt_ms;
        self.carry_ms = total % self.interval_ms;
        total / self.interval_ms
    }
}

/// 整体搬迁器：拿起设备并保留全部状态，放下后原样继续。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mover<T> {
    held: Option<T>,
}
impl<T> Mover<T> {
    /// 空手。
    pub fn new() -> Self {
        Self { held: None }
    }
    /// 拿起；手里已有设备则退回，不丢失。
    pub fn pick(&mut self, device: T) -> Result<(), T> {
        if self.held.is_some() {
            return Err(device);
        }
        self.held = Some(device);
        Ok(())
    }
    /// 放下。
    pub fn put(&mut self) -> Option<T> {
        self.held.take()
    }
}

/// 复制一件物品的谐谱成本：原谱的 2 倍。
pub fn replicate_cost(spec: &Spectrum) -> Spectrum {
    let mut c = Spectrum::default();
    c.add(spec, 2);
    c
}
