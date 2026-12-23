//! 储能塔的结构件：层、稳定器、能量口与收支面板。

use crate::vault_tower::{Eta, Tower, MAX_LAYERS};
use mw_coord::{shift, Coord};

/// 储能塔能量口的等级范围。
pub const PORT_TIERS: std::ops::RangeInclusive<u8> = 3..=7;
/// 稳定器相对核心的四个方向偏移（提议：紧邻核心的东南西北各一格）。
pub const STABILIZER_OFFSETS: [[i32; 3]; 4] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]];

/// 储能层的方块标识，层号不在 1 到 8 返回 `None`。
pub fn layer_id(n: u8) -> Option<String> {
    (1..=MAX_LAYERS)
        .contains(&n)
        .then(|| format!("base:vault_layer_t{n}"))
}

/// 由已放置的层号得层数：必须从第 1 层起连续，空则无效。
pub fn layers_from_placed(placed: &[u8]) -> Option<u8> {
    let n = placed.iter().copied().max()?;
    (n <= MAX_LAYERS && (1..=n).all(|l| placed.contains(&l))).then_some(n)
}

/// 缺失的稳定器坐标，按偏移表顺序。
pub fn missing_stabilizers(core: [Coord; 3], present: &[[Coord; 3]]) -> Vec<[Coord; 3]> {
    STABILIZER_OFFSETS
        .iter()
        .map(|o| shift(core, *o))
        .filter(|p| !present.contains(p))
        .collect()
}

/// 把稳定器检查结果写进塔：缺失时塔停止输入输出并带上缺失坐标，存量不丢。
pub fn apply_stabilizers(tower: &mut Tower, core: [Coord; 3], present: &[[Coord; 3]]) {
    tower.missing = missing_stabilizers(core, present);
}

/// 能量口方向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    /// 只输入。
    Input,
    /// 只输出。
    Output,
}

/// 一个能量口：方向、供电等级与每秒速率上限（单位）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Port {
    /// 方向，单独声明。
    pub dir: Dir,
    /// 供电等级，3 到 7。
    pub tier: u8,
    /// 每秒速率上限，单位；各等级的数值说明列未给，由调用方传入。
    pub cap_per_s: u64,
}

/// 能量口标识，等级不在 3 到 7 返回 `None`。
pub fn port_id(tier: u8) -> Option<String> {
    PORT_TIERS
        .contains(&tier)
        .then(|| format!("base:vault_port_t{tier}"))
}

/// 经过全部能量口后的塔速率：输入取供给与输入口总上限的较小者，输出同理。返回（输入, 被要求的输出）。
pub fn through_ports(ports: &[Port], supply: u64, demand: u64) -> (u64, u64) {
    let sum = |d: Dir| -> u64 {
        ports
            .iter()
            .filter(|p| p.dir == d)
            .map(|p| p.cap_per_s)
            .sum()
    };
    (supply.min(sum(Dir::Input)), demand.min(sum(Dir::Output)))
}

/// 收支面板读数。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PanelView {
    /// 存量，单位。
    pub stored: u64,
    /// 容量，单位。
    pub capacity: u64,
    /// 最近 60 秒的净流入，单位（负为净流出）。
    pub net_60s: i64,
    /// 充满或耗尽时刻。
    pub eta: Eta,
}

/// 读取面板：`input`、`demand` 为当前每秒输入与输出需求。
pub fn panel(tower: &Tower, input: u64, demand: u64) -> PanelView {
    PanelView {
        stored: tower.stored_units(),
        capacity: tower.capacity(),
        net_60s: tower.avg_net_per_s() * 60 / 1000,
        eta: tower.eta(input, demand),
    }
}
