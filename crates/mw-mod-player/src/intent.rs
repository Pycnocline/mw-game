//! 域意图：由操作表生成的纯数据。

use crate::{Mode, Pose};
use mw_runtime::Coord;
use mw_runtime::ResKey;

/// 背包槽位操作的种类。槽号都指当前模式背包的主背包格（前 9 格为快捷栏）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InvKind {
    /// 点选。`button` 0 左键、1 右键、2 双击（把同种物品凑到光标上）。
    Click,
    /// 拖放，覆盖 `slot..=slot2` 的所有格。`button` 0 平均分配、1 每格一件。
    Drag,
    /// 快速移动 `slot` 的整堆：快捷栏移向主背包，主背包移向快捷栏。
    QuickMove,
    /// 选中快捷栏第 `slot` 格。
    Select,
    /// 副手、收纳包、升级槽、背部槽、合成格、饰品槽的点选：`slot2` 选区（0 副手、1 收纳包、
    /// 2 升级槽、3 背部槽、4 合成格、6 饰品槽），`slot` 是区内格号。`button` 0 左键、1 右键、
    /// 2 整堆移进主背包。升级槽与背部槽会改变容量，缩小后放不下就整个操作作废。
    Section,
    /// 整理主背包，快捷栏和锁定的格不动。`slot` 不用；`button` 选整理规则：
    /// 0 按类别、1 按物品标识、2 数量多的在前。
    Sort,
    /// 切换主背包第 `slot` 格的锁定。
    Lock,
    /// 关窗：合成格和光标上的物品退回背包，放不下的留在原处。`slot` 不用。
    GridClear,
    /// 从光标向一格放下 `button` 件（1 到 255）：`slot2` 选区（同 `Section`，另加 5 主背包），
    /// `slot` 是区内格号。格子必须是空的或同种且放得下，光标上要有足够的件数。
    /// 拖放分配到不连续格时每格一条。
    Place,
}

/// 一次背包槽位操作，对应线上命令的 `kind, slot, slot2, button`。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InvOp {
    /// 操作种类。
    pub kind: InvKind,
    /// 主格号。
    pub slot: u16,
    /// 副格号，仅拖放用。
    pub slot2: u16,
    /// 按键，含义随 `kind`。
    pub button: u8,
}

/// 玩家域的操作。
#[derive(Clone, Debug, PartialEq)]
pub enum Op {
    /// 背包槽位操作，只在玩家自己的背包内移动，守恒账为空。
    Inv(InvOp),
    /// 给当前模式背包放入物品，整堆放不下则拒绝。账：`Mint(Spawn)` 到背包。
    Give {
        /// 物品键与完整附加数据。
        key: ResKey,
        /// 件数，至少 1。
        count: u32,
    },
    /// 清空当前模式的全部物品格与光标。账：背包到 `Burn(Consume)`。
    Clear,
    /// 从当前模式背包取走物品，不足则拒绝。账：背包到 `Burn(Consume)`。
    Take {
        /// 物品键与完整附加数据。
        key: ResKey,
        /// 件数，至少 1。
        count: u32,
    },
    /// 死亡交出物品：先把合成格和光标上的收回背包，再按清单取走。账同 `Take`。
    Surrender {
        /// 物品键与件数。
        stacks: Vec<(ResKey, u32)>,
    },
    /// 从副手格取走物品，不足则拒绝。账：背包到 `Burn(Consume)`。
    TakeOff {
        /// 物品键与完整附加数据。
        key: ResKey,
        /// 件数，至少 1。
        count: u32,
    },
    /// 一对一换容器，先扣再放以复用空出的格子。数量由返回列表长度确定。
    Exchange {
        /// 指定主格，或从背包按键扣料。
        slot: Option<u16>,
        /// 扣下的容器物品键。
        key: ResKey,
        /// 每个容器对应的返回物品，按序试放。
        returned: Vec<ResKey>,
    },
    /// 主背包第 `slot` 格的一件换成另一种物品（舀水、倒水换桶）：只有一件时新物品就放在原格，
    /// 否则原格减一、新物品归包，放不下整步拒绝。账同 `Exchange`。
    SwapOne {
        /// 主背包格序号。
        slot: u16,
        /// 换掉的物品键与完整附加数据。
        from: ResKey,
        /// 换来的物品键。
        to: ResKey,
    },
    /// 从主背包第 `slot` 格取走 `count` 件，该格须是 `key` 这种物品且够数，否则拒绝。
    /// 账：背包到 `Burn(Consume)`。窗口里“整格移进箱子”用它，保证扣的正是被点的那一格。
    TakeSlot {
        /// 主背包格序号。
        slot: u16,
        /// 物品键与完整附加数据。
        key: ResKey,
        /// 件数，至少 1。
        count: u32,
    },
    /// 从光标上拿着的那堆里取走 `count` 件，光标须是 `key` 这种物品且够数，否则拒绝。
    /// 账：背包到 `Burn(Consume)`。把拿在手上的东西存进库网时用。
    TakeCursor {
        /// 物品键与完整附加数据。
        key: ResKey,
        /// 件数，至少 1。
        count: u32,
    },
    /// 只改主背包一件物品的附加数据。新件留在原槽，余下的旧件归包，放不下整步拒绝。
    RewriteSlot {
        /// 主背包格序号。
        slot: u16,
        /// 期望的旧物品键与完整附加数据。
        from: ResKey,
        /// 同名物品的新键与完整附加数据。
        to: ResKey,
    },
    /// 创造物品栏取物，只有创造模式能用：`button` 0 左键、1 右键、2 放进背包、3 垃圾格、4 取满。
    /// 账：凭空来去，记 `Mint(Spawn)` 与 `Burn(Consume)`。`key` 在垃圾格操作里不用。
    Palette {
        /// 物品键。
        key: ResKey,
        /// 按键，含义见上。
        button: u8,
    },
    /// 合成格取成品。`dim` 为 2 或 3（格边长），`mode` 0 做一份放到光标、1 反复做直到背包放不下。
    /// 账：每份的原料记 `Burn(Consume)`，成品记 `Mint(Spawn)`。
    Craft {
        /// 合成格边长，2（随身）或 3（工作台）。
        dim: u8,
        /// 取法，含义见上。
        mode: u8,
    },
    /// 光标上的堆由 `from` 换成 `to`；`from` 必须等于现有光标，否则拒绝。
    /// 账：背包一侧按差额记账，不铸造不销毁，对侧由容器域的行对冲。
    SetCursor {
        /// 核对时看到的光标内容。
        from: Option<(ResKey, u32)>,
        /// 写入的新光标。
        to: Option<(ResKey, u32)>,
    },
    /// 手持工具磨损 `amount` 点，耗尽则工具消失。账：`ToolWear` 的销毁与铸造。
    WearHeld {
        /// 磨损点数，至少 1。
        amount: u32,
    },
    /// 在身护甲按一次受击原始伤害 `raw_damage` 扣除耐久，耗尽则损坏移除。
    DamageArmor {
        /// 减伤前的原始伤害点数。
        raw_damage: u32,
    },
    /// 切换模式。能否进入创造由宿主授权，本域不判。
    SwitchMode(Mode),
    /// 绑定个人重生点与床。
    BindRespawn {
        /// 重生的脚底位置。
        pos: [f64; 3],
        /// 绑定床的方块坐标。
        bed: Option<[Coord; 3]>,
    },
    /// 写入权威位姿，移动校验由调用方负责。
    SetPose(Pose),
    /// 发放玩家历练点数（饱和累加 `xp` 与 `total_xp_earned`）。
    AwardXp {
        /// 发放点数。
        amount: u64,
    },
    /// 扣除玩家历练点数（余额不足则拒绝）。
    SpendXp {
        /// 扣除点数。
        amount: u64,
    },
    /// 推进铭刻候选池序号 `ench_nonce`。
    BumpEnchNonce,
}

/// 域意图：谁、对哪个修订、做什么。
#[derive(Clone, Debug, PartialEq)]
pub struct Intent {
    /// 玩家号。
    pub player: u64,
    /// 客户端预期的玩家修订。`Some` 且与当前不符则 `Reject::Stale`。
    pub expect_rev: Option<u64>,
    /// 操作。
    pub op: Op,
}
