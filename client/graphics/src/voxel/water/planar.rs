//! 平面倒影：把相机翻到水面底下，再画一遍水面以上的不透明方块并打光。画面里看不到的
//! 东西（镜头下压时的对岸、画面外的树）也因此有倒影。着色器在 `shaders/top/water_planar.wgsl`。
//!
//! 相机是翻过去的一台普通相机，不是镜像矩阵，所以面的正反不变；水面按世界方向去查它的画面，
//! 不要求像素对齐，视野因此可以放宽，给被波纹掀到画面外的反射方向留余地。
//! 一张倒影只对一个水面高度成立，画面里有高低两片水时画两张。
use super::images::Images;
use super::looking::{uniform, Looking, PlanarCamera};
use crate::gpu_timer::GpuTimer;
use crate::view::{Lens, Rays, View};
use crate::voxel::VoxelRenderer;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec2, Vec3, Vec4};
use wgpu::*;

/// 每边是场景的几分之几（放宽视野之前）。
const SCALE: f32 = 0.6;
/// 视野横、竖各放宽多少倍。波纹主要把倒影上下拉开，竖向多留一些。
const ROOM: Vec2 = Vec2::new(1.15, 1.35);
/// 贴着水面多画这么一点，水边才不会漏出缝。
pub(super) const LAP: f32 = 0.02;
/// 没有的高度填这个。
pub(super) const ABSENT: f32 = -1e6;
/// 分别记波纹大小的水面高度有几个，与着色器里数组的长度一致。
const LEVELS: usize = 4;
/// 波纹大小跟上新值的快慢，每秒。加载范围变了，浪不会突然变高。
const EASE: f32 = 0.7;

/// 布局与着色器里的 `PlanarView` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Seen {
    view_proj: [f32; 16],
    rays: Rays,
    /// 倒过来的视点；`w` 是水面高度，没有这张倒影时是 `ABSENT`。
    eye: [f32; 4],
}

impl Seen {
    pub fn new(view_proj: Mat4, rays: Rays, eye: Vec3, height: f32) -> Self {
        Self {
            view_proj: view_proj.to_cols_array(),
            rays,
            eye: eye.extend(height).to_array(),
        }
    }
}

/// 布局与着色器里的 `Planar` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Block {
    views: [Seen; 2],
    /// 几个高度的水面各有多大的波纹：x 高度，y 比例。
    lively: [[f32; 4]; LEVELS],
}

pub(super) struct Planar {
    block: Buffer,
    images: Images,
    /// 两张倒影这一帧各照着哪个高度画。
    heights: [Option<f32>; 2],
    /// 各高度这一帧的波纹大小，和算它的时刻。
    lively: [[f32; 4]; LEVELS],
    then: f32,
}

/// 翻到高度 `height` 的水面底下的相机。
fn turned(view: &View, eye: Vec3, height: f32) -> Lens {
    let row = |i| view.steady.row(i).truncate();
    let (forward, up) = (row(3).normalize(), row(1).normalize());
    // 投影矩阵前两行的长度是半视野正切的倒数。
    let half = Vec2::new(1. / row(0).length(), 1. / row(1).length()) * ROOM;
    Lens {
        eye: Vec3::new(eye.x, 2. * height - eye.y, eye.z),
        forward: Vec3::new(forward.x, -forward.y, forward.z),
        // 镜头歪着时倒影跟着歪，盖住的范围才一样；反过来取，画面不上下颠倒。
        up: Vec3::new(-up.x, up.y, -up.z),
        fovy: half.y.atan() * 2.,
        aspect: half.x / half.y,
        far: view.rays.planes[1],
        // 只有运动信息用到时间，倒影不算运动信息。
        seconds: 0.,
    }
}

/// 剔除用的矩阵：近裁剪面换成水面，整个在水下的区块不画。
pub(super) fn above(view_proj: Mat4, height: f32) -> Mat4 {
    // 远裁剪面是第四行减第三行，系数取得小，它就退到天边去。
    let near = Vec4::new(0., 1., 0., LAP - height) * 1e-5;
    let mut t = view_proj.transpose();
    t.z_axis = near;
    t.transpose()
}

/// 倒影画面的尺寸。
fn size_for(scene: &Texture) -> [u32; 2] {
    let edge = |n: u32, room: f32| ((n as f32 * SCALE * room) as u32).max(1);
    [edge(scene.width(), ROOM.x), edge(scene.height(), ROOM.y)]
}

impl Planar {
    /// 先占一个像素，真要画倒影时再按画面大小建。
    pub fn new(v: &VoxelRenderer, device: &Device) -> Self {
        Self {
            block: uniform(device, "planar views", std::mem::size_of::<Block>()),
            images: Images::new(v, device, TextureFormat::Rgba16Float, [1; 2], 1),
            heights: [None; 2],
            lively: [[ABSENT, 0., 0., 0.]; LEVELS],
            then: 0.,
        }
    }

    /// 水面要读的几项，按绑定编号的先后。
    pub fn resources(&self) -> [BindingResource<'_>; 3] {
        [
            self.block.as_entire_binding(),
            BindingResource::TextureView(&self.images.color),
            BindingResource::TextureView(&self.images.depth),
        ]
    }

    /// 选定水面高度并备好各张倒影；`hidden` 表示水面被挡住，不用画。
    /// 返回贴图有没有换过，换过就要重建绑定组。
    pub fn prepare(
        &mut self,
        v: &VoxelRenderer,
        device: &Device,
        scene: &Texture,
        (view, eye): (&View, Vec3),
        hidden: bool,
    ) -> bool {
        let keys = v.chunks.keys();
        let clear = |slot: &u32| v.chunks.chunk(*slot).translucent.is_some();
        let seen = || {
            let slots = v.selection.slots().filter(clear);
            slots.map(|slot| keys[slot as usize])
        };
        self.settle(v, seen());
        self.heights = if hidden {
            [None; 2]
        } else {
            v.water.levels.choose(seen(), eye, self.heights)
        };
        let mut block = Block {
            lively: self.lively,
            ..Block::zeroed()
        };
        block.views.iter_mut().for_each(|out| out.eye[3] = ABSENT);
        let count = self.heights.iter().rposition(|h| h.is_some());
        let count = count.map_or(0, |last| last as u32 + 1);
        let size = size_for(scene);
        let fresh = count > 0 && !self.images.fits(scene.format(), size, count);
        if fresh {
            self.images = Images::new(v, device, scene.format(), size, count);
        }
        let each = self.images.each.iter_mut().zip(self.heights);
        for ((image, height), out) in each.zip(&mut block.views) {
            if let Some(height) = height {
                *out = image.aim(v, device, &turned(view, eye, height), height);
            }
        }
        v.queue
            .write_buffer(&self.block, 0, bytemuck::bytes_of(&block));
        fresh
    }

    fn used(&self) -> impl Iterator<Item = (usize, &Looking)> {
        let each = self.images.each.iter().zip(self.heights).enumerate();
        each.filter_map(|(k, (image, height))| height.map(|_| (k, image)))
    }

    /// 让各高度的波纹大小慢慢跟上按面积算出的值。
    fn settle(&mut self, v: &VoxelRenderer, seen: impl Iterator<Item = [i32; 3]>) {
        let now = v.globals_now.eye_time[3];
        let step = 1. - (-(now - self.then).max(0.) * EASE).exp();
        self.then = now;
        let before = self.lively;
        self.lively = v.water.levels.lively(seen).map(|(height, want)| {
            let old = before.iter().find(|l| (l[0] - height).abs() < 0.01);
            let size = old.map_or(want, |l| l[1] + (want - l[1]) * step);
            [height, size, 0., 0.]
        });
    }
}

/// 往第几张倒影上补画物体。
type DrawCubes<'a> = dyn Fn(&mut RenderPass<'_>, usize) + 'a;

impl VoxelRenderer {
    /// 这一帧要画的各张倒影：编号、视图投影矩阵、倒过来的视点和水面高度。
    pub(crate) fn planar_views(&self) -> impl Iterator<Item = (usize, PlanarCamera)> + '_ {
        let planar = self.wet().map(|(water, _)| &water.planar);
        let used = planar.into_iter().flat_map(|p| p.used());
        used.map(|(k, image)| (k, image.camera()))
    }

    /// 画平面倒影。须在阴影图和云影图之后、画水之前。
    /// `cubes` 往第几张倒影上补画不归这里管的物体，没有就不给。
    pub(crate) fn draw_planar(
        &self,
        encoder: &mut CommandEncoder,
        timer: Option<&GpuTimer>,
        cubes: Option<&DrawCubes<'_>>,
    ) {
        let Some((water, pipelines)) = self.wet() else {
            return;
        };
        let (Some(light), Some(shadow)) = (&self.active().light, &self.shadow) else {
            return;
        };
        let [solid, parts] = &pipelines.planar;
        for (k, image) in water.planar.used() {
            let more = cubes.map(|draw| move |pass: &mut RenderPass<'_>| draw(pass, k));
            let more = more.as_ref().map(|f| f as &dyn Fn(&mut RenderPass<'_>));
            image.paint(self, encoder, [solid, parts, light], shadow, more);
        }
        if let Some(t) = timer {
            t.mark(encoder, "planar");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn looking(eye: Vec3, forward: Vec3, up: Vec3) -> View {
        let lens = Lens {
            eye,
            forward,
            up,
            fovy: 1.2,
            aspect: 1.6,
            far: 4000.,
            seconds: 0.,
        };
        View {
            steady: lens.view_proj(),
            raster: lens.view_proj(),
            mip_bias: 0.,
            rays: lens.rays(Vec2::ZERO),
            encoding: crate::pipeline::Encoding::Linear,
        }
    }

    #[test]
    fn every_flat_reflection_is_inside_the_turned_view() {
        let eye = Vec3::new(120., 70., -340.);
        let height = 62.9;
        for (pitch, roll) in [
            (-0.9f32, 0f32),
            (-0.35, 0.),
            (-0.1, 0.),
            (0.2, 0.),
            (-0.35, 0.8),
        ] {
            let forward = Vec3::new(0.6 * pitch.cos(), pitch.sin(), -0.8 * pitch.cos());
            // 站在大环上时镜头会歪。
            let up = glam::Quat::from_axis_angle(forward, roll) * Vec3::Y;
            let view = looking(eye, forward, up);
            let turned = turned(&view, eye, height).view_proj();
            let r = &view.rays;
            for (x, y) in [(0., 0.), (1., 0.), (0., 1.), (1., 1.), (0.5, 0.5)] {
                let v = |a: [f32; 4]| Vec3::new(a[0], a[1], a[2]);
                let to = v(r.corner) + v(r.right) * x + v(r.down) * y;
                if to.y > -0.01 {
                    continue;
                }
                let on_water = eye + to * ((height - eye.y) / to.y);
                let away = on_water + Vec3::new(to.x, -to.y, to.z) * 7.;
                let [a, b] = [on_water, away].map(|p| turned.project_point3(p));
                // 反射光线在倒过来的画面里缩成一个点，并且留有余地。
                assert!(a.truncate().distance(b.truncate()) < 2e-3, "{a} {b}");
                assert!(a.x.abs() < 0.9 && a.y.abs() < 0.76, "{a}");
            }
        }
    }

    #[test]
    fn chunks_wholly_under_water_are_not_drawn() {
        use mw_scene::voxel::Frustum;
        let eye = Vec3::new(8., 70., 8.);
        let lens = turned(
            &looking(eye, Vec3::new(0., -0.2, -1.).normalize(), Vec3::Y),
            eye,
            62.9,
        );
        let f = Frustum::from_view_proj(above(lens.view_proj(), 62.9));
        assert!(!f.intersects_aabb([0., 32., -64.], [16., 48., -48.]));
        assert!(f.intersects_aabb([0., 48., -64.], [16., 64., -48.]));
        assert!(f.intersects_aabb([0., 64., -900.], [16., 80., -884.]));
    }
}
