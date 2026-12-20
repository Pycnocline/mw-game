//! 远距离输电内容规则：宽 2/4 能量口、母线与端站、中继塔、远程输电站。
//!
//! 纯整数逻辑，不读世界也不读时钟。容量与结算沿用 [`crate::lines`]、
//! [`crate::busbar`]、[`crate::remote`]，这里只负责按登记 id 查找并衔接。

use crate::{
    bus_flow, busbar_capacity, busbar_unlock_tier, port_cap, terminal_cap, BusResult, RemoteSettle,
    Units, BUSBAR_SEGMENT_MAX,
};

fn bare(id: &str) -> &str {
    id.strip_prefix("base:").unwrap_or(id)
}

fn tier_after(id: &str, prefix: &str) -> Option<u8> {
    bare(id).strip_prefix(prefix)?.parse().ok()
}

/// 按 `energy_port_t<级>_w<宽>` 解析能量口，只接受 1 至 7 级、宽 2 或 4；返回（能级，宽度）。
pub fn parse_wide_port(id: &str) -> Option<(u8, u8)> {
    let rest = bare(id).strip_prefix("energy_port_t")?;
    let (tier, width) = rest.split_once("_w")?;
    let (tier, width): (u8, u8) = (tier.parse().ok()?, width.parse().ok()?);
    ((1..=7).contains(&tier) && matches!(width, 2 | 4)).then_some((tier, width))
}

/// 宽能量口的输送上限：该级额定功率乘以宽度。
pub fn wide_port_limit(id: &str) -> Option<Units> {
    parse_wide_port(id).map(|(tier, width)| port_cap(tier, width))
}

/// 按 `busbar_t<解锁级>` 解析母线，返回母线级别 1 至 3（对应解锁能级 4、6、7）。
pub fn parse_busbar(id: &str) -> Option<u8> {
    let tier = tier_after(id, "busbar_t")?;
    (1..=3).find(|&level| busbar_unlock_tier(level) == tier)
}

/// 母线容量，不分能级：1 级 3,000、2 级 30,000、3 级 300,000。
pub fn busbar_limit(id: &str) -> Option<Units> {
    parse_busbar(id).map(busbar_capacity)
}

/// 按 `busbar_terminal_t<级>` 解析端站能级，1 至 7。
pub fn parse_terminal(id: &str) -> Option<u8> {
    tier_after(id, "busbar_terminal_t").filter(|t| (1..=7).contains(t))
}

/// 端站接段一侧的上限：该级额定功率乘以 4。
pub fn terminal_limit(id: &str) -> Option<Units> {
    parse_terminal(id).map(terminal_cap)
}

/// 按 `busbar_relay_t<解锁级>` 解析中继塔，返回对应母线级别 1 至 3。
pub fn parse_relay(id: &str) -> Option<u8> {
    let tier = tier_after(id, "busbar_relay_t")?;
    (1..=3).find(|&level| busbar_unlock_tier(level) == tier)
}

/// 中继塔之间每段母线是否合法：长度 1 至 64 格。
pub fn relay_span_ok(length: u32) -> bool {
    (1..=BUSBAR_SEGMENT_MAX).contains(&length)
}

/// 一条母线上若干批请求经两端端站过母线：整条链路的上限取三者最小。
/// `terminal_a`、`terminal_b` 与 `bus` 都是登记 id；任一 id 不合法时返回 `None`。
pub fn bus_link(
    terminal_a: &str,
    terminal_b: &str,
    bus: &str,
    demand: &[Units],
) -> Option<BusResult> {
    Some(bus_flow(
        terminal_limit(terminal_a)?,
        terminal_limit(terminal_b)?,
        busbar_limit(bus)?,
        demand,
    ))
}

/// 远程输电站成对结算：`a_surplus` 是发送端可转出余量，`b_demand` 是接收端需求。
pub fn remote_pair(a_surplus: Units, b_demand: Units) -> RemoteSettle {
    crate::remote_settle(a_surplus, b_demand)
}
