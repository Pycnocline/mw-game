//! 第一人称的手和手里的东西：单独一张多重采样图层，叠在成品画面上。
//!
//! 画在场景、超分、景深和插帧之后、界面之前，所以不会穿墙、不拖影、不被虚化；
//! 生成帧上叠同一张图层。受光用体素渲染器这一帧的天空与太阳数据，见 `shader.wgsl`。
//!
//! 调用方每帧给一次视图空间里的三角形和贴图（[`HandFrame`]），不给就不画。
mod layer;
mod pipelines;

#[cfg(test)]
pub(crate) use pipelines::SOURCE;

use crate::voxel::compose::Image;
use crate::voxel::pack::Tier;
use crate::Renderer;
use bytemuck::{Pod, Zeroable};
use glam::{Mat3, Mat4};
use pipelines::Kit;
use wgpu::*;

/// 手自己的垂直视野，与游戏视野无关，疾跑时手不变形。
pub const HAND_FOV: f32 = 68.;
/// 贴图统一的边长，不同边长的按最近邻缩放。
const IMAGE: u32 = 64;

/// [`HandVertex::image`] 带这一位时画火苗：`uv` 同世界里的火苗面片，`normal` 放底色。
pub const FLAME_IMAGE: u32 = 1 << 31;

/// 视图空间（+X 右，+Y 上，-Z 前）里的一个顶点。
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq, Pod, Zeroable)]
pub struct HandVertex {
    pub pos: [f32; 3],
    pub normal: [f32; 3],
    pub uv: [f32; 2],
    pub image: u32,
}

/// 手所在处的光，0..1。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HandLight {
    pub sky: f32,
    pub block: f32,
    /// 朝太阳方向没被挡住的程度。
    pub sun: f32,
}

pub struct HandFrame<'a> {
    /// 每三个顶点一个三角形。
    pub vertices: &'a [HandVertex],
    /// `images` 变了才换号；相同号码沿用已上传的贴图。
    pub key: u64,
    pub images: &'a [Image],
    /// 视图空间到世界空间的旋转。
    pub view_to_world: Mat3,
    pub light: HandLight,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    proj: [f32; 16],
    axes: [[f32; 4]; 3],
    light: [f32; 4],
}

/// 这一帧要画的手。
#[derive(Default)]
pub(crate) struct ViewModel {
    kit: Option<Kit>,
    /// 为零时不画。
    count: u32,
    pending: Option<Uniform>,
}

impl Renderer {
    /// 给出这一帧第一人称的手；`None` 或空网格就不画。每帧在 [`Renderer::draw`] 之前调用。
    pub fn set_hand(&mut self, frame: Option<HandFrame<'_>>) {
        self.hand.count = 0;
        self.hand.pending = None;
        let Some(f) = frame.filter(|f| !f.vertices.is_empty() && !f.images.is_empty()) else {
            return;
        };
        if self.voxel.is_none() {
            return;
        }
        let s = &self.screen;
        let kit = self
            .hand
            .kit
            .get_or_insert_with(|| Kit::new(&s.device, s.format));
        kit.upload(&s.device, &s.queue, f.key, f.images, f.vertices);
        let aspect = s.size[0] as f32 / s.size[1].max(1) as f32;
        let proj = Mat4::perspective_rh(HAND_FOV.to_radians(), aspect, 0.02, 8.);
        let m = f.view_to_world;
        let l = f.light;
        self.hand.pending = Some(Uniform {
            proj: proj.to_cols_array(),
            axes: [m.x_axis, m.y_axis, m.z_axis].map(|a| a.extend(0.).to_array()),
            light: [l.sky, l.block, l.sun, 0.],
        });
        self.hand.count = f.vertices.len() as u32;
    }

    /// 在每个 `targets` 上叠手。场景画完、界面之前调用。
    pub(crate) fn draw_hand(
        &mut self,
        encoder: &mut CommandEncoder,
        targets: [Option<&TextureView>; 2],
    ) {
        let count = self.hand.count;
        let (Some(kit), Some(uniform), Some(voxels)) =
            (&mut self.hand.kit, self.hand.pending, &self.voxel)
        else {
            return;
        };
        if count == 0 {
            return;
        }
        let mode = match voxels.tier() {
            Tier::Baseline => 0.,
            Tier::Low | Tier::High => 1.,
            Tier::Top => 2.,
        };
        let mut uniform = uniform;
        uniform.light[3] = mode;
        let s = &self.screen;
        let exposure = self.stage.post.as_ref().map(|p| p.exposure());
        let (globals, day) = voxels.light_buffers();
        kit.draw(
            &s.device,
            &s.queue,
            encoder,
            pipelines::Draw {
                size: s.size,
                uniform: bytemuck::bytes_of(&uniform),
                globals,
                day,
                exposure,
                count,
                targets,
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::voxel::{pack::ShaderPack, textures::TileSet};

    #[test]
    fn set_hand_none_clears_count_and_pending_uniform() {
        let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
            return;
        };
        gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
            .expect("着色器包");
        let verts = [HandVertex {
            pos: [0.0, 0.0, -1.0],
            normal: [0.0, 0.0, 1.0],
            uv: [0.0, 0.0],
            image: 0,
        }; 3];
        let images = [Image::new(2, 2, vec![255; 16]).expect("测试贴图")];
        gpu.set_hand(Some(HandFrame {
            vertices: &verts,
            key: 1,
            images: &images,
            view_to_world: Mat3::IDENTITY,
            light: HandLight::default(),
        }));
        assert_eq!(gpu.hand.count, 3);
        assert!(gpu.hand.pending.is_some());

        gpu.set_hand(None);
        assert_eq!(gpu.hand.count, 0);
        assert!(gpu.hand.pending.is_none());
    }
}
