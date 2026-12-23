//! 宿主接口：区域建造器读写真实世界、背包与能量所需的最小集合。
//!
//! 本模块只定义接口，不依赖世界、背包或其他模块的类型；单机与服务端各写一层薄适配实现它们。
//! 方块编号 0 表示空气；`block as item` 的对应（挖下什么、放置用什么）由宿主决定。

pub use mw_gear::tools_area_builder_later::Cell;

/// 某种方块在背包与联网存储里的数量或空位。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pool {
    /// 背包里的数量或空位。
    pub bag: u64,
    /// 联网存储里的数量或空位；没有联网存储写 0。
    pub net: u64,
}

/// 区域建造器要用的世界、背包与能量。
///
/// 规划阶段只调用读方法，不改任何东西；提交阶段才调用写方法，且写之前已核对过所有读到的量。
pub trait AreaHost {
    /// 方块编号；区块未加载返回 `None`。
    fn block(&self, cell: Cell) -> Option<u32>;
    /// 改一格。规划已保证区块加载，宿主不得失败。
    fn set_block(&mut self, cell: Cell, block: u32);
    /// 该方块可取的数量。
    fn stock(&self, block: u32) -> Pool;
    /// 该方块还能收下的数量。
    fn room(&self, block: u32) -> Pool;
    /// 取走 `n` 个：先背包，不够且 `use_net` 时再取联网存储。
    fn take(&mut self, block: u32, n: u64, use_net: bool);
    /// 放入 `n` 个：先背包，放不下且 `use_net` 时再放联网存储。
    fn give(&mut self, block: u32, n: u64, use_net: bool);
    /// 可用能量。
    fn energy(&self) -> u64;
    /// 扣能量。规划已保证不超过 [`AreaHost::energy`]。
    fn spend_energy(&mut self, n: u64);
    /// 该格机器的配置；不是机器返回 `None`。默认宿主没有机器。
    fn machine(&self, _cell: Cell) -> Option<MachineSettings> {
        None
    }
    /// 把配置写到该格的机器上，只改配置，不动内部物品、进度和预留；该格不是机器返回 `false`。
    fn set_machine(&mut self, _cell: Cell, _settings: &MachineSettings) -> bool {
        false
    }
}

/// 机器配置：六面输入输出设置、档位与过滤。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MachineSettings {
    /// 六面设置。
    pub faces: [u8; 6],
    /// 档位。
    pub tier: u8,
    /// 过滤条目。
    pub filter: Vec<String>,
}

/// 铺线单元的形状。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteShape {
    /// 路径端点。
    End,
    /// 直段。
    Straight,
    /// 转角。
    Corner,
}

/// 铺好的一个单元，供宿主按形状与连接方向选方块状态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteCell {
    /// 位置。
    pub pos: Cell,
    /// 形状。
    pub shape: RouteShape,
    /// 连接方向位：0 为 +x、1 为 -x、2 为 +y、3 为 -y、4 为 +z、5 为 -z。
    pub links: u8,
}

/// 铺线结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteReport {
    /// 已铺的单元。
    pub placed: Vec<RouteCell>,
    /// 因缺料、缺能量或遇到已有方块而停下的位置；铺完为 `None`。
    pub stopped_at: Option<Cell>,
    /// 已耗能量。
    pub energy_used: u64,
}

/// 铺线路径格数上限（待平衡）。
pub const ROUTE_CELL_CAP: u64 = 4096;

/// 区域建造器的五种操作。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaOp {
    /// 只在空气格放置方块，耗料。
    Fill,
    /// 挖回区域里的全部方块，占存放空间。
    Clear,
    /// 把非空气格换成指定方块，既耗料又占空间。
    Replace,
    /// 记录区域内的方块，不改世界。
    Copy,
    /// 把复制记录放进空气格，耗料。
    Paste,
}

/// 一次区域作业的请求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AreaRun {
    /// 建造器编号。
    pub id: u32,
    /// 操作。
    pub op: AreaOp,
    /// 区域的两个对角格；`None` 取测绘桩选区。粘贴时只取最小角。
    pub corners: Option<[Cell; 2]>,
    /// 填充与替换放置的方块编号，需大于 0。
    pub block: u32,
    /// 本次可用的游戏毫秒。
    pub budget_ms: u64,
}

/// 作业提前停下的原因。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AreaStop {
    /// 缺料，`missing` 为从停下处起整个区域还未处理的块数。
    Stock {
        /// 未处理块数。
        missing: u64,
    },
    /// 收纳空间不足，`remaining` 同上。
    Space {
        /// 未处理块数。
        remaining: u64,
    },
    /// 能量不足。
    Energy,
}

/// 一次区域作业的结果。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AreaReport {
    /// 已处理的格数（含无需改动而跳过的格）。
    pub done: u64,
    /// 实际改动的格数。
    pub changed: u64,
    /// 已耗能量。
    pub energy_used: u64,
    /// 已用游戏毫秒（向上取整）。
    pub elapsed_ms: u64,
    /// 因资源停下的原因；因时间用尽而没做完时为 `None`。
    pub stop: Option<AreaStop>,
}
