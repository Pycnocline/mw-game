//! 领域特征：`check` 产出计划与账，`apply` 在暂存差量上叠加。

use super::{Ledger, Pin, Reject};

/// 暂存差量。绝对写入（“槽 3 := X”，不是“槽 3 加 2”），可编码。
pub trait Stage: Default {
    /// 是否没有任何写入。
    fn is_empty(&self) -> bool;
    /// 编码为字节，同一差量编码结果相同。
    fn encode(&self) -> Vec<u8>;
    /// 从字节还原，格式不符返回说明。
    fn decode(bytes: &[u8]) -> Result<Self, String>;
}

/// 核对通过的结果：域内私有计划、读写的修订、守恒账。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Checked<P> {
    /// 域内私有计划，纯数据。
    pub plan: P,
    /// 读到的作用域及修订。
    pub reads: Vec<Pin>,
    /// 将写入的作用域及修订。
    pub writes: Vec<Pin>,
    /// 本域参与的守恒账。
    pub ledger: Ledger,
}

/// 领域契约。`check`、`apply` 是纯函数：不扣料、不写事件、不读时钟，
/// 毫秒与随机数经 `Intent` 传入，同输入同输出。
pub trait Domain {
    /// 域名，等于 `System::name`。
    const ID: &'static str;
    /// 纯数据意图，由操作表生成。
    type Intent;
    /// 域内私有计划，纯数据。
    type Plan;
    /// 只读视图，通常是由域包定义、宿主实现的 dyn 特征。
    type View: ?Sized;
    /// 暂存差量。
    type Stage: Stage;

    /// 在视图上核对意图，返回计划与账；拒绝时状态未变。
    fn check(view: &Self::View, intent: &Self::Intent) -> Result<Checked<Self::Plan>, Reject>;

    /// 在“视图加本操作已暂存差量”上叠加计划，后一次调用看得到前一次的结果。
    fn apply(view: &Self::View, stage: &mut Self::Stage, plan: &Self::Plan) -> Result<(), Reject>;
}
