//! 紧凑长方体与参数化 `Piece` 中间表示定义。
//!
//! 所有坐标均为相对于站点锚点 `anchor` 的纯整数局部坐标。

pub use crate::compile::{compile_site_pieces, smoke_pieces, ChunkOp, CompiledSite};
use crate::palette::MatToken;

/// 水平轴向（用于拱券等方向性几何原语）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Axis2 {
    /// 沿 X 轴展开。
    X,
    /// 沿 Z 轴展开。
    Z,
}

/// 绕 Y 轴的 90° 整数旋转档位。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Rot4 {
    /// 0°（默认朝北）。
    R0,
    /// 顺时针 90°。
    R90,
    /// 顺时针 180°。
    R180,
    /// 顺时针 270°。
    R270,
}

/// 交互设施与语义标记种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum FixtureKind {
    /// 照明灯笼。
    Lantern,
    /// 地面火把。
    Torch,
    /// 篝火。
    Campfire,
    /// 青铜钟。
    Bell,
    /// 工作台。
    Workbench,
    /// 熔炉。
    Furnace,
    /// 普通储物箱。
    Chest,
    /// 遗迹封存宝箱（`UNBREAKABLE` 契约块）。
    SealedChest,
    /// 遗迹封印档案柜（`UNBREAKABLE` 契约块）。
    SealedArchive,
    /// 可选信号灯（无 `mw-circuit` 注入时回退为灯笼）。
    SignalLamp,
}

/// 固定 6 遍栅格化阶段顺序（严禁依赖哈希迭代顺序）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Pass {
    /// Pass A：地下开挖与入口切挖。
    Excavate = 0,
    /// Pass B：坡地基座与桥墩。
    Foundation = 1,
    /// Pass C：主体结构外壳。
    Shell = 2,
    /// Pass D：交互设施与装饰。
    Fixtures = 3,
    /// Pass E：风化与生态侵蚀。
    Weathering = 4,
    /// Pass F：安全兜底。
    Safety = 5,
}

impl Pass {
    /// 严格升序的 6 遍绘制清单。
    pub const ALL: [Pass; 6] = [
        Pass::Excavate,
        Pass::Foundation,
        Pass::Shell,
        Pass::Fixtures,
        Pass::Weathering,
        Pass::Safety,
    ];
}

/// 紧凑几何原语（纯整数坐标，相对站点原点）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Piece {
    /// 实心或外壳长方体；`flags` 预留 X/Z 镜像位（对齐长方体数据压缩思路）。
    Cuboid {
        /// 局部最小角 `[x, y, z]`（含）。
        min: [i16; 3],
        /// 局部最大角 `[x, y, z]`（含）。
        max: [i16; 3],
        /// 语义材质令牌。
        token: MatToken,
        /// 预留标志位（如镜像对称）。
        flags: u8,
    },
    /// 空心房体：一次表达六面墙板与可选空气内腔。
    HollowBox {
        /// 局部最小角 `[x, y, z]`（含）。
        min: [i16; 3],
        /// 局部最大角 `[x, y, z]`（含）。
        max: [i16; 3],
        /// 墙体语义材质令牌。
        wall: MatToken,
        /// 是否将内腔置为空气。
        air: bool,
    },
    /// 参数化整数抛物拱（S2 完善栅格化）。
    Arch {
        /// 拱脚起点局部坐标。
        origin: [i16; 3],
        /// 跨度。
        span: u8,
        /// 矢高。
        rise: u8,
        /// 进深。
        depth: u8,
        /// 展开轴向。
        axis: Axis2,
        /// 材质令牌。
        token: MatToken,
    },
    /// 参数化圆柱/圆环/穹顶截面（S2 完善栅格化）。
    Ring {
        /// 底面中心局部坐标。
        base: [i16; 3],
        /// 半径。
        radius: u8,
        /// 高度。
        height: u8,
        /// 环厚。
        thickness: u8,
        /// 材质令牌。
        token: MatToken,
    },
    /// 参数化楼梯（S2 完善栅格化）。
    Stair {
        /// 起点局部坐标。
        from: [i16; 3],
        /// 终点局部坐标。
        to: [i16; 3],
        /// 楼梯宽度。
        width: u8,
        /// 是否螺旋上升。
        spiral: bool,
        /// 材质令牌。
        token: MatToken,
    },
    /// 交互设施与语义标记。
    Fixture {
        /// 设施局部坐标。
        pos: [i16; 3],
        /// 朝向。
        rot: Rot4,
        /// 设施种类。
        kind: FixtureKind,
        /// 语义扩展标签。
        tag: u16,
    },
}
