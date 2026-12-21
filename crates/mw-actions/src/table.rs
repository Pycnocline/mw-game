//! 操作表：每种操作的检查顺序、应用顺序与守恒白名单。

use crate::OpKind;
use mw_runtime::action::Reason;

/// 玩家域名。
pub const PLAYER: &str = "base:player";
/// 地形域名。
pub const TERRAIN: &str = "base:terrain";
/// 容器域名。
pub const CONTAINERS: &str = "base:containers";
/// 掉落域名。
pub const DROPS: &str = "base:drops";

/// 一种操作的固定流程。顺序由本表决定，不由宿主决定。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpSpec {
    /// 操作种类。
    pub kind: OpKind,
    /// 检查顺序，每个域至多出现一次。
    pub check: &'static [&'static str],
    /// 应用顺序，后一个域看得到前一个域已暂存的结果。
    pub apply: &'static [&'static str],
    /// 允许出现的非守恒原因。
    pub allowed: &'static [Reason],
}

static BREAK: OpSpec = OpSpec {
    kind: OpKind::Break,
    check: &[PLAYER, TERRAIN, CONTAINERS, DROPS],
    apply: &[CONTAINERS, TERRAIN, PLAYER, DROPS],
    allowed: &[Reason::BlockDrop, Reason::ToolWear],
};
static USE_BLOCK: OpSpec = OpSpec {
    kind: OpKind::UseBlock,
    check: &[PLAYER, TERRAIN, CONTAINERS],
    apply: &[PLAYER, TERRAIN, CONTAINERS],
    allowed: &[Reason::Consume],
};
static PICKUP: OpSpec = OpSpec {
    kind: OpKind::Pickup,
    check: &[PLAYER, DROPS],
    apply: &[DROPS, PLAYER],
    allowed: &[],
};
static INV: OpSpec = OpSpec {
    kind: OpKind::Inv,
    check: &[PLAYER],
    apply: &[PLAYER],
    allowed: &[],
};
static PALETTE: OpSpec = OpSpec {
    kind: OpKind::Palette,
    check: &[PLAYER],
    apply: &[PLAYER],
    // 创造物品栏取物凭空来去：生成与消耗。
    allowed: &[Reason::Spawn, Reason::Consume],
};
static CRAFT: OpSpec = OpSpec {
    kind: OpKind::Craft,
    check: &[PLAYER],
    apply: &[PLAYER],
    // 合成消耗原料、凭空产出成品。
    allowed: &[Reason::Spawn, Reason::Consume],
};
static CONTAINER: OpSpec = OpSpec {
    kind: OpKind::Container,
    check: &[CONTAINERS, PLAYER],
    apply: &[CONTAINERS, PLAYER],
    allowed: &[],
};

// 弃置记消耗，撤销按服务端的记录恢复。普通箱包互转仍不允许生成和消耗。
static DISPOSAL: OpSpec = OpSpec {
    kind: OpKind::Disposal,
    check: &[CONTAINERS, PLAYER],
    apply: &[CONTAINERS, PLAYER],
    allowed: &[Reason::Consume, Reason::Spawn],
};

static THROW: OpSpec = OpSpec {
    kind: OpKind::Throw,
    check: &[PLAYER, DROPS],
    apply: &[PLAYER, DROPS],
    // 创造模式丢出手持格的一份不扣料，凭空多出来的一份记为生成。
    allowed: &[Reason::Spawn],
};

/// 查某种操作的固定流程。
pub fn spec(kind: OpKind) -> &'static OpSpec {
    match kind {
        OpKind::Break => &BREAK,
        OpKind::UseBlock => &USE_BLOCK,
        OpKind::Pickup => &PICKUP,
        OpKind::Inv => &INV,
        OpKind::Disposal => &DISPOSAL,
        OpKind::Container => &CONTAINER,
        OpKind::Throw => &THROW,
        OpKind::Palette => &PALETTE,
        OpKind::Craft => &CRAFT,
    }
}
