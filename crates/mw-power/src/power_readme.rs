//! 能量口规则：输送上限等于该级额定功率乘以宽度，且只连一个电网段。
//!
//! 纯整数逻辑，不读世界也不读时钟。本组是宽 1 的 1 至 7 级能量口。

use crate::types::{rated_power, Port, Power, MAX_TIER};

/// 本组能量口的宽度。
pub const PORT_WIDTH: u8 = 1;

/// 一个能量口最多连接的电网段数。
pub const MAX_SEGMENTS: usize = 1;

/// 按登记 id 解析出的能量口规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PortSpec {
    /// 能级，1 至 7。
    pub tier: u8,
    /// 宽度。
    pub width: u8,
}

/// 连接能量口时的失败原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PortError {
    /// 要连接的电网段多于 [`MAX_SEGMENTS`]。
    TooManySegments,
    /// 电网段能级与能量口能级不同。
    TierMismatch,
}

/// 解析 `energy_port_t<级>_w<宽>`（可带 `base:` 前缀）；不是本组格式时返回 `None`。
pub fn parse_port_id(id: &str) -> Option<PortSpec> {
    let rest = id.strip_prefix("base:").unwrap_or(id);
    let rest = rest.strip_prefix("energy_port_t")?;
    let (tier, width) = rest.split_once("_w")?;
    let (tier, width) = (tier.parse::<u8>().ok()?, width.parse::<u8>().ok()?);
    ((1..=MAX_TIER).contains(&tier) && width >= 1).then_some(PortSpec { tier, width })
}

impl PortSpec {
    /// 输送上限，单位 单位/秒：该级额定功率乘以宽度。
    pub fn limit(&self) -> Power {
        rated_power(self.tier) * u64::from(self.width)
    }

    /// 在电网节点 `node` 处按序号 `seq` 建立对应的能量口。
    pub fn to_port(&self, node: usize, seq: u32) -> Port {
        Port {
            node,
            tier: self.tier,
            width: self.width,
            seq,
        }
    }
}

/// 把能量口接到若干电网段（以各段能级表示）：只能连一个段，且能级必须一致。
pub fn connect(spec: &PortSpec, segment_tiers: &[u8]) -> Result<u8, PortError> {
    if segment_tiers.len() > MAX_SEGMENTS {
        return Err(PortError::TooManySegments);
    }
    match segment_tiers.first() {
        Some(&t) if t != spec.tier => Err(PortError::TierMismatch),
        _ => Ok(spec.tier),
    }
}
