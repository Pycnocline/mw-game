//! 计划与订单对外的只读类型，单机界面和联机查询都用它。

/// 计划里一种物品的账。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlanRow {
    /// 物品编号。
    pub item: u32,
    /// 直接用库存的数量。
    pub used: u64,
    /// 缺的数量，没有库存也做不出来。
    pub missing: u64,
    /// 要现做的数量。
    pub made: u64,
}

/// 确认下单前给玩家看的计划。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlanView {
    /// 缺料的排在前面。
    pub rows: Vec<PlanRow>,
    /// 能否开工。
    pub ready: bool,
}

/// 订单此刻的状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OrderState {
    /// 正常进行。
    Running,
    /// 网络忙，等空出调度位和算力。
    Queued,
    /// 供料口旁的机器没有接手或没出货。
    NoPower,
    /// 机器输出格满了。
    OutputFull,
    /// 供料口旁没有机器。
    NoMachine,
    /// 机器被别的订单占着。
    MachineBusy,
    /// 机器迟迟不出货。
    Overdue,
    /// 下单的终端断网了，进度暂停。
    Offline,
    /// 产物或退料放不进网络。
    StorageFull,
    /// 已撤单，等机器里的料做完。
    Cancelling,
    /// 已撤单。
    Cancelled,
    /// 全部做完。
    Done,
    /// 常备规则：够数，或正在补。
    Keeping,
    /// 常备规则：缺料，一件也补不出。
    KeepShort,
}

/// 订单列表里的一行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OrderView {
    /// 订单号。
    pub id: u64,
    /// 要做的物品编号。
    pub item: u32,
    /// 下单数量。
    pub qty: u64,
    /// 已完成批数。
    pub done: u64,
    /// 总批数。
    pub total: u64,
    /// 当前状态。
    pub state: OrderState,
}
