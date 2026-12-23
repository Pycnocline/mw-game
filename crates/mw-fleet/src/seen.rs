//! 服务端告诉客户端的载具样子。字节格式归联机层，这里只有内容。
use crate::gauge::Gauge;
use crate::heading::Heading;
use mw_motion::Pose;
use mw_vehicle::Controls;

/// 客户端问服务端周围有哪些载具时带上的。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleAsk {
    /// 正在开车时的按键。
    pub controls: Option<Controls>,
    /// 手里已有的载具编号和方块修订，没变的不用再发方块。
    pub known: Vec<(u32, u64)>,
}

/// 玩家周围的载具。没列出来的就是没了，或走远了。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleFrame {
    /// 姿态对应的游戏时间，毫秒。
    pub now_ms: u64,
    /// 在哪个维度。换维度时迟到的一份靠它认出来。
    pub dim: String,
    /// 自己正在开哪辆。
    pub driving: Option<u32>,
    /// 自己开的那辆的对接和用电状况；没在开就是空的。
    pub gauge: Gauge,
    /// 上一条载具命令为什么没成。
    pub told: Option<String>,
    /// 由近到远。
    pub vehicles: Vec<VehicleView>,
}

/// 一辆载具此刻的样子。
#[derive(Clone, Debug, PartialEq)]
pub struct VehicleView {
    /// 编号，在所在维度里不重复。
    pub key: u32,
    /// 方块的修订。
    pub revision: u64,
    /// 核心在载具的哪一格；撞断下来的部分没有。
    pub core: Option<[i32; 3]>,
    /// 车头朝向，载具坐标。
    pub heading: Heading,
    /// 谁在开。
    pub driver: Option<u64>,
    /// 油门、转向、升降，各 -1 到 1。只用来画轮子和桨。
    pub levers: [f32; 3],
    /// 姿态和速度。
    pub pose: Pose,
    /// 全部方块；手里那份没过时就不带。
    pub blocks: Option<VehicleBlocks>,
}

/// 一辆载具的方块。
#[derive(Clone, Debug, Default, PartialEq)]
pub struct VehicleBlocks {
    /// 用到的方块名。
    pub names: Vec<String>,
    /// 位置，和它在 `names` 里的序号。
    pub cells: Vec<([i32; 3], u16)>,
}

/// 站在载具或大环上挖一格或放一格的请求，坐标都是那里自己的格子。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeckEdit {
    /// 载具编号。
    pub space: u32,
    /// 被点的格子；放的时候，新方块在它的 `face` 面外。
    pub pos: [i32; 3],
    /// 命中面：0 为 +x，1 为 -x，2 为 +y，3 为 -y，4 为 +z，5 为 -z。挖的时候 6 表示不要掉落。
    pub face: u8,
    /// 放的时候用哪只手（0 主手、1 副手）和放置环境编码，挖的时候没有。
    pub put: Option<(u8, u8)>,
}
