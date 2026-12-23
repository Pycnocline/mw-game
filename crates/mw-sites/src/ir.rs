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

/// 聚落与外部玩法包之间的语义地块标签。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tag {
    /// 农田预留院落（底座表现为泥土/水沟/栅栏/野花；装有 `farm` 包时可升级为活态耕地）。
    FarmPlot,
    /// 平坦 `7×7` 货场坪（底座为普通货场，预留给未来工厂拓展岗位）。
    CargoYard,
    /// 公共核心锚点区。
    CivicAnchor,
    /// 居民住宅地块。
    Home,
    /// 工坊地块。
    Workshop,
}

/// 聚落验真锚点方块类别（供单机与独立服务端校验区块已加载且匹配，防误触发入住）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MarkerKind {
    /// 广场水井水体（`base:water`）。
    WellWater,
    /// 广场青铜钟（`base:bronze_bell`）。
    BronzeBell,
    /// 绿洲水池水体（`base:water`）。
    OasisPool,
    /// 浅岸码头甲板（`base:planks`）。
    DockPlank,
    /// 冻原聚炉篝火（`base:campfire`）。
    HearthCampfire,
    /// 工匠工作台（`base:workbench`）。
    Workbench,
    /// 铁匠熔炉（`base:furnace`）。
    Furnace,
    /// 居民木床（`base:bed`）。
    Bed,
}

impl MarkerKind {
    /// 返回该验真锚点在注册表中对应的合法方块名称列表。
    pub const fn block_names(self) -> &'static [&'static str] {
        match self {
            MarkerKind::WellWater | MarkerKind::OasisPool => &["base:water"],
            MarkerKind::BronzeBell => &["base:bronze_bell"],
            MarkerKind::DockPlank => &["base:planks"],
            MarkerKind::HearthCampfire => &["base:campfire"],
            MarkerKind::Workbench => &["base:workbench"],
            MarkerKind::Furnace => &["base:furnace"],
            MarkerKind::Bed => &["base:bed"],
        }
    }
}

/// 聚落地块功能分区（与 `mw-village::Profession` 对应但不依赖 `mw-village`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlotZone {
    /// 中心公共锚点广场。
    Anchor,
    /// 农夫工坊与院落。
    Farmer,
    /// 石匠工坊。
    Mason,
    /// 铁匠工坊。
    Smith,
    /// 行商摊位。
    Peddler,
    /// 居民住宅。
    Home,
    /// 预留平坦 `7×7` 货场坪。
    CargoYard,
}

/// 单个聚落地块的只读空间与入住元数据。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlotMeta {
    /// 地块最小角世界坐标 `[x, y, z]`。
    pub origin: [i64; 3],
    /// 地块主朝向（90° 整数旋转）。
    pub rot: Rot4,
    /// 沿 X 轴宽度（格）。
    pub width: i64,
    /// 沿 Z 轴进深（格）。
    pub depth: i64,
    /// 功能分区。
    pub zone: PlotZone,
    /// 住宅床位世界坐标（仅住宅地块）。
    pub bed_pos: Option<[i64; 3]>,
    /// 行当工位世界坐标（仅工坊地块）。
    pub workstation_pos: Option<[i64; 3]>,
    /// 村民首次入住时的确定性落脚点世界坐标。
    pub spawn_pos: [i64; 3],
    /// 语义扩展标签（例如农夫院落的 `Tag::FarmPlot`）。
    pub tag: Option<Tag>,
}

/// 聚落与 `mw-village` 经济账本间的只读空间契约（不依赖 `mw-village`）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VillageBlueprintMeta {
    /// 稳定站点键（直接兼容 `VillageState::founded: BTreeSet<[i64; 2]>`）。
    pub site_key: [i64; 2],
    /// 聚落原型标识。
    pub archetype: u16,
    /// 验真锚点（水井水体、`bronze_bell` 等），供双端防误生成校验。
    pub anchor_markers: Vec<([i64; 3], MarkerKind)>,
    /// 绑定行当工位、床位与村民出生落脚点的地块清单。
    pub plots: Vec<PlotMeta>,
}
