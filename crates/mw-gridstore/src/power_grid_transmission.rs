//! 变压器与电网扫描仪规则：变压器连接相邻两级，容量按高侧额定功率，双向无损。
//!
//! 纯整数逻辑，不读世界也不读时钟。

use crate::{port_cap, rated, transformer_capacity, Units};

/// 变压器高侧的接口宽度。
pub const HIGH_WIDTH: u8 = 1;
/// 变压器低侧的接口宽度。
pub const LOW_WIDTH: u8 = 4;

/// 按登记 id 解析出的变压器规格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TransformerSpec {
    /// 高侧能级，1 至 7。
    pub high_tier: u8,
}

/// 能量流经变压器的方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    /// 从高侧流向低侧。
    HighToLow,
    /// 从低侧流向高侧。
    LowToHigh,
}

/// 解析 `transformer_t<高侧级>`（可带 `base:` 前缀）；不是变压器 id 时返回 `None`。
pub fn parse_transformer_id(id: &str) -> Option<TransformerSpec> {
    let rest = id.strip_prefix("base:").unwrap_or(id);
    let tier: u8 = rest.strip_prefix("transformer_t")?.parse().ok()?;
    (1..=7)
        .contains(&tier)
        .then_some(TransformerSpec { high_tier: tier })
}

impl TransformerSpec {
    /// 低侧能级，比高侧低一级。
    pub fn low_tier(&self) -> u8 {
        self.high_tier - 1
    }

    /// 容量，单位 单位/秒：高侧额定功率，两个方向相同。
    pub fn capacity(&self) -> Units {
        transformer_capacity(self.high_tier)
    }

    /// 高侧接口上限：高侧额定功率乘以高侧宽度。
    pub fn high_port_cap(&self) -> Units {
        port_cap(self.high_tier, HIGH_WIDTH)
    }

    /// 低侧接口上限：低侧额定功率乘以低侧宽度。
    pub fn low_port_cap(&self) -> Units {
        port_cap(self.low_tier(), LOW_WIDTH)
    }

    /// 一秒内请求 `request` 单位时实际送到对侧的量：不超过容量，无损，与方向无关。
    pub fn pass(&self, request: Units, _dir: Direction) -> Units {
        request.min(self.capacity())
    }
}

/// 电网扫描仪读到的一条线缆：已用量与容量。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CableReading {
    /// 当前已用，单位 单位/秒。
    pub used: Units,
    /// 容量，单位 单位/秒；为 0 的线缆不参与瓶颈判断。
    pub capacity: Units,
}

/// 瓶颈位置：负载率（已用 / 容量）最高的线缆下标，并列取靠前者；没有有效线缆时为 `None`。
pub fn bottleneck(cables: &[CableReading]) -> Option<usize> {
    let mut best: Option<usize> = None;
    for (i, c) in cables.iter().enumerate().filter(|(_, c)| c.capacity > 0) {
        let better = best.is_none_or(|b| {
            let p = cables[b];
            u128::from(c.used) * u128::from(p.capacity)
                > u128::from(p.used) * u128::from(c.capacity)
        });
        if better {
            best = Some(i);
        }
    }
    best
}

/// 该能级的额定功率，供扫描视图显示段能级对应的上限。
pub fn segment_rated(tier: u8) -> Units {
    rated(tier)
}
