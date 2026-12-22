//! Plain data describing a grid. Nothing here reads a world.

pub type Power = u64;
/// Milliunits.
pub type Energy = u64;

pub const MAX_TIER: u8 = 7;

/// Rated power of an energy tier: 10 units/s at tier 0, tripling per tier.
pub fn rated_power(tier: u8) -> Power {
    10 * 3u64.pow(u32::from(tier.min(MAX_TIER)))
}

/// An energy port. `seq` orders attachment: the earliest source or store in a
/// segment fixes its tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    pub node: usize,
    pub tier: u8,
    pub width: u8,
    pub seq: u32,
}

impl Port {
    pub fn capacity(&self) -> Power {
        rated_power(self.tier) * u64::from(self.width)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LinkKind {
    /// Usable only in a segment whose tier is at most `rated_tier`.
    Cable { rated_tier: u8 },
    /// Joins tier `high_tier` on side `a` to `high_tier - 1` on side `b`.
    Transformer { high_tier: u8 },
    /// Busbar terminal: side `a` is a grid segment that must run at `tier`,
    /// side `b` is a tierless busbar segment. Energy flows both ways, so any
    /// tier of segment can share one bus without a chain of transformers.
    Terminal { tier: u8 },
    /// One end pair of a remote link: both sides are grid segments of the
    /// same tier, anywhere in the world. A segment with no tier takes its
    /// partner's.
    Remote,
    /// One-way valve: energy flows only from side `a` to side `b`. Both sides are grid
    /// segments of the same tier (a segment with no tier takes its partner's), as for a
    /// remote link, and `capacity` limits the forward flow.
    Diode,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub a: usize,
    pub b: usize,
    pub kind: LinkKind,
    /// Units per second, shared by both directions.
    pub capacity: Power,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SourceKind {
    /// Burns stored fuel energy on demand, one-to-one.
    Fuel,
    /// Sun, wind, water or heat: output is set externally and cannot be stored.
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Source {
    pub port: Port,
    pub kind: SourceKind,
    /// Lower value is drawn first.
    pub priority: u8,
    pub max_output: Power,
}

/// Which sources may charge a store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChargeMode {
    FreeOnly,
    Any,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Store {
    pub port: Port,
    pub capacity: Energy,
    /// Units per second lost while energy is held.
    pub leak: Power,
    pub charge: ChargeMode,
    pub priority: u8,
    /// 同一台储能的附加端口填主条目下标，存量、漏电和功率上限都记在主条目上。
    /// 主条目与单端口储能为 `None`。见 [`crate::Grid::add_store_port`]。
    pub shared: Option<usize>,
}

/// A consumer asks for exactly `demand` or nothing, as with a whole batch.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoadReq {
    pub id: usize,
    /// `port.tier` is the highest tier the device accepts.
    pub port: Port,
    pub min_tier: u8,
    pub demand: Power,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GridSpec {
    pub nodes: usize,
    pub links: Vec<Link>,
    pub sources: Vec<Source>,
    pub stores: Vec<Store>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TermStatus {
    Ok,
    /// Another terminal fixed a different tier on this segment first.
    TierConflict,
    /// Segment tier above what the device accepts. Only this face is isolated.
    Overvoltage,
    /// Segment tier below what the recipe needs.
    TierTooLow,
    /// The segment has no tier because nothing feeds it.
    NoSupply,
}

/// 可跨线程传递的电网只读状态快照。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PowerSnapshot {
    /// 发电机可用总功率，单位/秒。
    pub available: u64,
    /// 负载申请的总功率，单位/秒。
    pub requested: u64,
    /// 经过线路限制和整批分配后实际获得的功率，单位/秒。
    pub granted: u64,
    /// 从世界开局起实际供给的累计电量，毫单位。
    pub delivered: u128,
}
