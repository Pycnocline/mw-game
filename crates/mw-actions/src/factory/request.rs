//! 工厂窗口操作的请求。

use mw_mod_factory::FactoryOp;
use mw_runtime::action::Pin;

/// 一次工厂窗口请求，字段含义同 [`crate::Request`]。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FactoryRequest {
    /// 发令的玩家编号。
    pub player: u64,
    /// 玩家的操作序号，幂等键的一部分。
    pub op: u64,
    /// 游戏毫秒，由宿主传入。
    pub now_ms: u64,
    /// 到达队列的序号。
    pub seq: u64,
    /// 操作本体：种类、机器坐标、物品名与件数。
    pub action: FactoryOp,
    /// 客户端预期的修订，核对时必须仍与当前一致。
    pub expect: Vec<Pin>,
}
