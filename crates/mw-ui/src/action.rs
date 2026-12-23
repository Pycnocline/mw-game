use mw_items::ItemStack;

use crate::form_screen::FormChoice;
use crate::label_screen::TagChoice;
use crate::list_screen::ListChoice;
use crate::route_screen::RouteChoice;
use crate::settings::Settings;
use crate::vault_screen::VaultQuery;

/// 界面交给游戏处理的结果。界面本身不碰世界。
// 设置整份放在里面，比别的项大；一次点击才有一个，不值得装箱。
#[allow(clippy::large_enum_variant)]
#[derive(Clone, Debug, PartialEq)]
pub enum UiAction {
    /// 把物品丢到玩家面前。
    Drop(ItemStack),
    /// 界面已关闭，客户端应重新接管鼠标。
    Closed,
    /// 有界面打开，客户端应释放鼠标。
    Opened,
    SettingsChanged(Box<Settings>),
    /// 实验页点了第几项，以及点完是开是关。
    ToggleLab(usize, bool),
    /// 实验页点了“跑性能测试”。
    LabBench,
    /// 设置页点了“性能测试…”：宿主保存并离开当前界面，换到性能测试页。
    OpenPerfTest,
    /// 玩家在标签页点了应用。游戏把它写进标签表并给手持打标机对准的线路打标。
    ApplyTag(TagChoice),
    /// 玩家在名单页点了应用：各行名单按打开时的顺序。
    ApplyLists(ListChoice),
    /// 玩家在设置表单点了应用或取下。
    ApplyForm(FormChoice),
    /// 玩家在调度节点页点了应用：完整的新设置行，第一条是清空。
    ApplyRoute(RouteChoice),
    /// 同频窗口向宿主提交设置或存取，等待权威快照后刷新。
    Frequency {
        pos: [i32; 3],
        spec: String,
    },
    /// 砂床窗口里做了一件事，窗口保持打开。
    Casting(crate::casting_screen::CastingCmd),
    /// 站点页按下了第几个按钮，页面保持打开。
    SitePress(usize),
    /// 库网终端的查询条件变了，游戏重新查询并换上新条目。
    VaultQuery(VaultQuery),
    /// 从库网取出，流体 `amount` 是毫升。取出的东西放进背包由游戏处理。
    VaultTake {
        fluid: bool,
        key: u32,
        amount: u64,
    },
    /// 把背包这一格整堆存入库网。
    VaultPut {
        slot: usize,
    },
    /// 把光标上拿着的物品存入库网，`one` 为真只存一件。
    VaultPutCursor {
        one: bool,
    },
    /// 合成终端的摆放变了：外壳据此算出成品预览并换上。
    VaultPattern([Option<u32>; 9]),
    /// 点了成品：按摆放从网络取料制作，`all` 为真时连续做到上限。
    VaultCraft {
        pattern: [Option<u32>; 9],
        all: bool,
    },
    /// 编码终端的摆放变了：外壳据此算出合成成品。
    PatternEdit(Box<crate::pattern_screen::PatternCells>),
    /// 把摆好的内容写成一张工艺卡。
    PatternWrite(Box<crate::pattern_screen::PatternCells>),
    /// 供料终端：取下第 `group` 组第 `slot` 格的卡。
    PatternTake {
        group: usize,
        slot: usize,
    },
    /// 供料终端：把手持的卡放进这个空格。
    PatternPut {
        group: usize,
        slot: usize,
    },
    /// 库网终端：给这种物品下单。
    OrderOpen {
        item: u32,
    },
    /// 库网终端：打开订单进度。
    OrderJobs,
    /// 下单窗口：算一份计划。
    OrderPlan {
        item: u32,
        qty: u64,
    },
    /// 下单窗口：确认开工。
    /// 让网络里这种物品保持不少于 `qty` 个。
    OrderKeep {
        item: u32,
        qty: u64,
    },
    OrderStart {
        item: u32,
        qty: u64,
    },
    /// 订单列表：撤单、放弃或清除。
    OrderCancel {
        id: u64,
    },
    /// 磁盘驱动器窗口：取出这个盘位里的盘。
    DriveEject {
        slot: usize,
    },
    /// 磁盘驱动器窗口：把手持的盘插进这个空盘位。
    DriveInsert {
        slot: usize,
    },
    /// 通用机柜窗口：点了这个插槽（插手上的部件，或拆下来，由外壳决定）。
    CabinetClick {
        slot: usize,
    },
    /// 玩家明确点下销毁或取回按钮。
    Dispose {
        recover: bool,
    },
    /// 玩家在轮盘、交互菜单或动作搜索里选了一个动作；宿主按 id 执行。
    RunAction(String),
    /// 轮盘摆法改了，设置里已换上新的，宿主落盘。
    WheelChanged(Vec<String>),
    SaveGame,
    QuitToTitle,
    ExitGame,
}
