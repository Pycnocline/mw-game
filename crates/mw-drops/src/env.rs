//! 掉落物物理环境参数：参考系样本、材质默认配对与进出空间速度换算。

use mw_physics::{
    FrameSample, MaterialDef, MaterialId, MaterialPairOverride, DEFAULT_BASE_GRAVITY,
};
use mw_space::Grid;

/// 掉落物默认材质参数（与普通固体默认一致）。
pub const DEFAULT_DROP_MATERIAL: MaterialDef = MaterialDef {
    static_friction: 0.90,
    kinetic_friction: 0.75,
    restitution: 0.0,
};

/// 支撑面默认材质参数（当 [`crate::Field`] 未覆盖材质时使用）。
pub const DEFAULT_SURFACE_MATERIAL: MaterialDef = MaterialDef {
    static_friction: 0.90,
    kinetic_friction: 0.75,
    restitution: 0.0,
};

/// 掉落物默认材质标识。
pub const DEFAULT_DROP_MATERIAL_ID: &str = "base:drop";

/// 支撑面默认材质标识。
pub const DEFAULT_SURFACE_MATERIAL_ID: &str = "base:plain";

/// 单步推进时注入掉落物的物理环境（重力场、参考系加速度与材质配对）。
#[derive(Clone, Debug, PartialEq)]
pub struct DropEnv {
    /// 当前物理步所属参考系样本（含局部重力、平动加速度、角速度与角加速度）。
    pub frame: FrameSample,
    /// 掉落物质量（正有限无量纲项目质量单位）。
    pub mass: f32,
    /// 掉落物材质标识。
    pub drop_material_id: MaterialId,
    /// 掉落物材质参数。
    pub drop_material: MaterialDef,
    /// 可选材质配对覆盖表（未命中时走 `mw-physics` 默认 `sqrt` 配对公式）。
    pub overrides: Vec<MaterialPairOverride>,
    /// 大气终端下落速度上限；`None` 表示真空或无阻力限制。
    pub terminal_speed: Option<f32>,
    /// 是否启用水流与浮力介质作用。
    pub allow_medium: bool,
    /// 掉落物所在格子；`None` 或 `Grid::Straight` 表示直角格子。
    pub grid: Option<Grid>,
}

impl DropEnv {
    /// 构造普通世界默认环境（静止系、`g = 20.0`、带水流介质）。
    #[must_use]
    pub fn overworld(gravity: f32, terminal_speed: f32) -> Self {
        Self {
            frame: FrameSample::stationary(0, [0.0, -f64::from(gravity), 0.0]),
            mass: 1.0,
            drop_material_id: MaterialId(DEFAULT_DROP_MATERIAL_ID.to_owned()),
            drop_material: DEFAULT_DROP_MATERIAL,
            overrides: Vec::new(),
            terminal_speed: (terminal_speed.is_finite() && terminal_speed > 0.0)
                .then_some(terminal_speed),
            allow_medium: true,
            grid: None,
        }
    }

    /// 构造真空参考系环境（关闭终端速度夹紧与介质作用，供甲板/舱内/旋转站使用）。
    #[must_use]
    pub fn vacuum(frame: FrameSample) -> Self {
        Self {
            frame,
            mass: 1.0,
            drop_material_id: MaterialId(DEFAULT_DROP_MATERIAL_ID.to_owned()),
            drop_material: DEFAULT_DROP_MATERIAL,
            overrides: Vec::new(),
            terminal_speed: None,
            allow_medium: false,
            grid: None,
        }
    }

    /// 设置掉落物所在格子形状（如弯曲环面）。
    #[must_use]
    pub fn with_grid(mut self, grid: Grid) -> Self {
        self.grid = Some(grid);
        self
    }

    /// 构造带基准重力 `g₀ = 20.0` 的静止环境。
    #[must_use]
    pub fn base_overworld() -> Self {
        Self::overworld(DEFAULT_BASE_GRAVITY as f32, 30.0)
    }

    /// 为本环境设置显式材质配对覆盖表。
    #[must_use]
    pub fn with_overrides(mut self, overrides: Vec<MaterialPairOverride>) -> Self {
        self.overrides = overrides;
        self
    }

    /// 设置掉落物材质标识与参数。
    #[must_use]
    pub fn with_drop_material(mut self, id: MaterialId, def: MaterialDef) -> Self {
        self.drop_material_id = id;
        self.drop_material = def;
        self
    }
}

impl Default for DropEnv {
    fn default() -> Self {
        Self::base_overworld()
    }
}

/// 掉离载具甲板上方多少格视为离开载具（与玩家附着滞留高度一致）。
pub const VEHICLE_LEAVE_ABOVE: f32 = 3.0;

/// 判断局部坐标 `pos` 是否已离开载具包围盒（滚出边缘、掉出底部或高出甲板超过 [`VEHICLE_LEAVE_ABOVE`]）。
///
/// 包围盒 `bounds = (min, max)` 为两端闭区间的载具非空气方块格坐标：
/// 水平方向超出 `[min - RADIUS, max + 1 + RADIUS]`、
/// 底部低于 `min[1] + RADIUS`（不再位于任何底板之上，避免交接瞬间穿入地面）、
/// 或顶部高于 `max[1] + 1 + VEHICLE_LEAVE_ABOVE` 时判定为离开载具。
#[must_use]
pub fn outside_vehicle_bounds(pos: [f32; 3], bounds: ([i32; 3], [i32; 3])) -> bool {
    let (min, max) = bounds;
    if min[0] > max[0] || min[1] > max[1] || min[2] > max[2] {
        return true;
    }
    let r = crate::physics::RADIUS;
    pos[0] < min[0] as f32 - r
        || pos[0] > (max[0] + 1) as f32 + r
        || pos[2] < min[2] as f32 - r
        || pos[2] > (max[2] + 1) as f32 + r
        || pos[1] < min[1] as f32 + r
        || pos[1] > (max[1] + 1) as f32 + VEHICLE_LEAVE_ABOVE
}

/// 掉落物离开运动参考系进入外层系：只叠加一次表面速度 `surface_vel_outer`。
///
/// 避免脱离瞬间清零切向速度或重复叠加成两倍。
#[must_use]
pub fn release_to_outer_vel(vel_local_in_outer: [f64; 3], surface_vel_outer: [f64; 3]) -> [f64; 3] {
    [
        vel_local_in_outer[0] + surface_vel_outer[0],
        vel_local_in_outer[1] + surface_vel_outer[1],
        vel_local_in_outer[2] + surface_vel_outer[2],
    ]
}

/// 掉落物从外层系进入运动参考系：只扣除一次表面速度 `surface_vel_outer`，与 [`release_to_outer_vel`] 互逆。
#[must_use]
pub fn enter_from_outer_vel(vel_outer: [f64; 3], surface_vel_outer: [f64; 3]) -> [f64; 3] {
    [
        vel_outer[0] - surface_vel_outer[0],
        vel_outer[1] - surface_vel_outer[1],
        vel_outer[2] - surface_vel_outer[2],
    ]
}

/// 按实际出手点位置（而非脚底甲板半径）计算脱离运动参考系时的外层初速度：
/// `v₀ = V + ω × r_hand + v_rel + Δv`。
#[must_use]
pub fn release_throw_vel_outer(
    frame_vel_outer: [f64; 3],
    frame_spin_outer: [f64; 3],
    hand_offset_from_origin_outer: [f64; 3],
    player_rel_vel_outer: [f64; 3],
    throw_dv_outer: [f64; 3],
) -> [f64; 3] {
    let tangent = corotating_tangent_vel(frame_spin_outer, hand_offset_from_origin_outer);
    [
        frame_vel_outer[0] + tangent[0] + player_rel_vel_outer[0] + throw_dv_outer[0],
        frame_vel_outer[1] + tangent[1] + player_rel_vel_outer[1] + throw_dv_outer[1],
        frame_vel_outer[2] + tangent[2] + player_rel_vel_outer[2] + throw_dv_outer[2],
    ]
}

/// 计算随体系角速度 `spin_local`（rad/s）下，距转轴矢径 `r_local` 处的共转切向速度 `ω × r`。
#[must_use]
pub fn corotating_tangent_vel(spin_local: [f64; 3], r_local: [f64; 3]) -> [f64; 3] {
    [
        spin_local[1] * r_local[2] - spin_local[2] * r_local[1],
        spin_local[2] * r_local[0] - spin_local[0] * r_local[2],
        spin_local[0] * r_local[1] - spin_local[1] * r_local[0],
    ]
}
