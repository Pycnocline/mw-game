//! 拍倒影时第一人称的自己：镜头带着身体左右走一段，再站定挥手里的东西。

use glam::Vec3;
use mw_play::{VistaView, VoxelGame};
use mw_scene::voxel::figure::Person;

use crate::moving::People;

/// 走多久才站定，秒。
const WALK_SECONDS: f32 = 4.;
/// 左右各走出多远，格；多久走一个来回，秒。
const SWAY: f32 = 1.6;
const ROUND: f32 = 4.;
/// 眼睛离脚底多高，和玩家站着时相同。
const EYE: f32 = 1.62;
/// 手里拿的东西。
const TOOL: &str = "base:tool_pickaxe";

/// 照剧本走动的自己。
pub struct Myself {
    /// 出发时的眼睛。
    from: Vec3,
    /// 开拍前先走到的地方。
    ahead: Vec3,
    right: Vec3,
    at: VistaView,
}

impl Myself {
    /// 设了 `MW_SELF` 才有，值是先往前走几格再开拍。
    pub fn from_env(at: &VistaView) -> Option<Self> {
        let ahead: f32 = std::env::var("MW_SELF").ok()?.parse().unwrap_or(0.);
        let yaw = at.yaw.to_radians();
        Some(Self {
            from: Vec3::from(at.eye),
            ahead: Vec3::new(yaw.sin(), 0., -yaw.cos()) * ahead,
            right: Vec3::new(yaw.cos(), 0., yaw.sin()),
            at: *at,
        })
    }

    /// 第 `t` 秒时镜头比机位挪开多少。
    pub fn offset(&self, t: f32) -> Vec3 {
        let turn = t.clamp(0., WALK_SECONDS) / ROUND * std::f32::consts::TAU;
        self.ahead + self.right * (SWAY * turn.sin())
    }

    /// 第 `t` 秒的样子。只投影子和进倒影，和游戏里第一人称一样。
    pub fn people(&self, game: &VoxelGame, t: f32) -> People {
        let feet = self.from + self.offset(t) - Vec3::Y * EYE;
        let me = Person {
            pitch: self.at.pitch.to_radians(),
            grounded: Some(true),
            acting: t > WALK_SECONDS,
            held: Some(game.held_shape_of(TOOL)),
            ..Person::standing(0, feet, self.at.yaw.to_radians())
        };
        People {
            seen: Vec::new(),
            unseen: Some(me),
            holding: [(0, TOOL.to_owned())].into(),
        }
    }
}
