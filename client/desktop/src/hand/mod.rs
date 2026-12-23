//! 第一人称的手：认出手里是什么，按动作摆好，连同所在处的光交给渲染器。
//!
//! 模型和动作在 `mw_scene::voxel::held`（不碰材质包和显卡），贴图和形状在 [`assets`]，
//! 画法在 `mw_graphics::viewmodel`。这里只做接线。
pub(crate) mod assets;

use assets::{Assets, Thing};
use glam::{Mat3, Mat4, Vec3};
use mw_graphics::viewmodel::{HandFrame, HandLight, HandVertex, FLAME_IMAGE};
use mw_graphics::Renderer;
use mw_items::{ItemRegistry, ItemStack};
use mw_play::VoxelGame;
use mw_scene::voxel::held::{self, HandMotion, Quad};

/// 手臂在手里的朝向：从握点向右下方伸回身边。
fn arm_turn(empty: bool) -> Mat4 {
    let turned = Mat4::from_rotation_y(std::f32::consts::PI + 0.55) * Mat4::from_rotation_x(-0.62);
    // 空手时整只手往画面里抬一点。
    let lift = if empty {
        Vec3::new(-0.05, 0.06, -0.02)
    } else {
        Vec3::ZERO
    };
    Mat4::from_translation(lift) * turned
}

/// 这一帧的情况。
pub struct View<'a> {
    pub held: Option<ItemStack>,
    pub items: &'a ItemRegistry,
    pub eye: Vec3,
    pub forward: Vec3,
    pub up: Vec3,
    /// 第三人称、指挥台、死亡、隐藏界面时不画手；手里的光源照样亮。
    pub shown: bool,
    pub input: held::Input,
}

#[derive(Default)]
pub struct Hand {
    motion: HandMotion,
    /// 读不出材质包时只提示一次，不画手。
    assets: Option<Option<Assets>>,
    /// 正在显示的东西：键和它的网格、贴图。
    thing: Option<(u64, Option<Thing>)>,
    images: Vec<mw_graphics::voxel::compose::Image>,
    vertices: Vec<HandVertex>,
    sun: f32,
    sway: held::Sway,
}

/// 物品对应的键，空手是 0。
pub fn key_of(held: Option<ItemStack>) -> u64 {
    held.map_or(0, |s| u64::from(s.item.0) + 1)
}

impl Hand {
    pub fn update(&mut self, gpu: &mut Renderer, game: &VoxelGame, view: View<'_>) {
        let key = key_of(view.held);
        let block = view.held.and_then(|s| game.bindings().block_of(s.item));
        let glow = block.map_or(0., |b| game.held_emission(b));
        let feet_eye = game.player().body.pos.as_vec3() + Vec3::Y * game.player().body.eye_height;
        let sun_dir = gpu.voxels().and_then(|(v, _)| {
            v.hand_lamp = [
                f64::from(feet_eye.x),
                f64::from(feet_eye.y),
                f64::from(feet_eye.z),
                f64::from(glow),
            ];
            v.sky_override.map(|s| Vec3::from(s.sun_dir))
        });
        let pose = self.motion.step(&held::Input { key, ..view.input });
        if !view.shown {
            return gpu.set_hand(None);
        }
        if self.thing.as_ref().is_none_or(|(k, _)| *k != pose.key) {
            // 收起旧东西时它已经换掉了：这时画的还是上一份网格。
            if pose.key == key {
                self.load(game, &view, pose.key);
            }
        }
        let Some((_, thing)) = &self.thing else {
            return gpu.set_hand(None);
        };
        let forward = view.forward.normalize_or(Vec3::NEG_Z);
        let right = forward.cross(view.up).normalize_or(Vec3::X);
        let up = right.cross(forward);
        let view_to_world = Mat3::from_cols(right, up, -forward);
        self.vertices.clear();
        let mut images = 0;
        if let Some(t) = thing {
            let place = pose.hand * t.local;
            push(&mut self.vertices, &t.quads, place, 0);
            images = t.images.len() as u32;
            push_flames(
                &mut self.vertices,
                t,
                place,
                view_to_world.transpose() * Vec3::Y,
                &mut self.sway,
                view.input.dt,
            );
        }
        let arm = pose.hand * arm_turn(thing.is_none());
        push(&mut self.vertices, &held::arm(), arm, images);

        // 月亮当主光时太阳在地下，朝反方向找遮挡。
        let sun = sun_dir.map_or(Vec3::Y, |d| if d.y < 0. { -d } else { d });
        let open = game.sun_reaches(view.eye, sun);
        self.sun += (open - self.sun) * (1. - (-10. * view.input.dt).exp());
        let [sky, block_light] = game.hand_light_at(view.eye);
        gpu.set_hand(Some(HandFrame {
            vertices: &self.vertices,
            key: pose.key,
            images: &self.images,
            view_to_world,
            light: HandLight {
                sky,
                block: block_light.max(glow),
                sun: self.sun,
            },
        }));
    }

    fn load(&mut self, game: &VoxelGame, view: &View<'_>, key: u64) {
        let assets = self.assets.get_or_insert_with(|| {
            Assets::load()
                .map_err(|e| eprintln!("手持模型不可用：{e}"))
                .ok()
        });
        let Some(assets) = assets else { return };
        let thing = view.held.and_then(|stack| {
            let def = view.items.get(stack.item);
            let block = game.bindings().block_of(stack.item);
            let name = block
                .and_then(|b| mw_world::BlockRegistry::def(game.registry(), b))
                .map(|d| d.name.clone());
            name.and_then(|n| assets.block(&n))
                .or_else(|| assets.item(&def.key, def.icon_name()))
        });
        self.images = thing.as_ref().map_or_else(Vec::new, |t| t.images.clone());
        self.images.extend(assets.arm());
        self.thing = Some((key, thing));
        self.sway = Default::default();
    }
}

/// 手里东西上的火苗。`up` 是世界的上方在视图里的方向。
fn push_flames(
    out: &mut Vec<HandVertex>,
    thing: &Thing,
    place: Mat4,
    up: Vec3,
    sway: &mut held::Sway,
    dt: f32,
) {
    let Some((first, _)) = thing.flames.first() else {
        return;
    };
    let bend = sway.step(place.transform_point3(Vec3::from(first.foot)), up, dt);
    for (order, (flame, tone)) in thing.flames.iter().enumerate() {
        for q in flame.cards(place, up, bend, order) {
            for k in [0, 1, 2, 0, 2, 3] {
                out.push(HandVertex {
                    pos: q.pos[k],
                    normal: *tone,
                    uv: q.uv[k],
                    image: FLAME_IMAGE,
                });
            }
        }
    }
}

/// 把手坐标系的面摆到视图空间，贴图编号加上 `first`。
fn push(out: &mut Vec<HandVertex>, quads: &[Quad], place: Mat4, first: u32) {
    let turn = Mat3::from_mat4(place);
    for q in quads {
        let normal = (turn * Vec3::from(q.normal)).normalize_or_zero().to_array();
        for k in [0, 1, 2, 0, 2, 3] {
            out.push(HandVertex {
                pos: place.transform_point3(Vec3::from(q.pos[k])).to_array(),
                normal,
                uv: q.uv[k],
                image: u32::from(q.image) + first,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_block_of_the_pack_can_be_held() {
        let assets = Assets::load().unwrap();
        let names: Vec<String> = assets.block_names();
        let missing: Vec<&String> = names.iter().filter(|n| assets.block(n).is_none()).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn the_arm_has_one_image_per_part() {
        assert_eq!(Assets::load().unwrap().arm().len(), held::ARM_IMAGES.len());
    }
}
