//! 视角模式：第一人称、背后和正面。只改“相机放在哪、朝哪看”，
//! 瞄准、挖掘和放置仍然用真实眼位发射线，不受视角影响。

use crate::ray::raycast;
use crate::voxel::{Medium, VoxelView};
use glam::{DVec3, Vec3};

/// F5 在三种视角之间循环。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ViewMode {
    #[default]
    First,
    /// 相机在玩家背后，朝玩家看的方向看。
    Back,
    /// 相机在玩家前方，回头看玩家。
    Front,
}

impl ViewMode {
    /// 第一人称 → 背后 → 正面 → 第一人称。
    pub fn next(self) -> Self {
        match self {
            Self::First => Self::Back,
            Self::Back => Self::Front,
            Self::Front => Self::First,
        }
    }
}

/// 相机离眼位的最远距离，单位：格。
pub const THIRD_PERSON_DISTANCE: f32 = 4.0;
/// 相机与墙面至少留的间隙，防止镜头穿进方块。
const WALL_MARGIN: f32 = 0.25;

/// 返回渲染用的 `(相机位置, 朝向)`。第一人称原样返回；
/// 背后和正面沿视线反方向或正方向取 [`THIRD_PERSON_DISTANCE`]，遇到实心方块就拉近。
pub fn render_view<V: VoxelView + ?Sized>(
    v: &V,
    mode: ViewMode,
    eye: DVec3,
    forward: Vec3,
) -> (DVec3, Vec3) {
    let Some(dir) = forward.try_normalize() else {
        return (eye, forward);
    };
    let away = match mode {
        ViewMode::First => return (eye, forward),
        ViewMode::Back => -dir,
        ViewMode::Front => dir,
    };
    let reach = THIRD_PERSON_DISTANCE + WALL_MARGIN;
    let free = match raycast(v, eye, away, reach) {
        Some(hit) if v.medium(hit.cell) == Medium::Solid => {
            (hit.distance - WALL_MARGIN).clamp(0.0, THIRD_PERSON_DISTANCE)
        }
        _ => THIRD_PERSON_DISTANCE,
    };
    (
        eye + (away * free).as_dvec3(),
        if mode == ViewMode::Front { -dir } else { dir },
    )
}
