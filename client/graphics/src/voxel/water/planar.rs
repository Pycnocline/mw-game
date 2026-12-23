//! 平面倒影：把相机翻到水面底下，再画一遍水面以上的不透明方块并打光；镜头在水里时反过来，
//! 翻到水面以上，画水面以下的部分，给全反射用。画面里看不到的
//! 东西（镜头下压时的对岸、画面外的树）也因此有倒影。着色器在 `shaders/top/water_planar.wgsl`。
//!
//! 相机是翻过去的一台普通相机，不是镜像矩阵，所以面的正反不变；水面按世界方向去查它的画面，
//! 不要求像素对齐，视野因此可以放宽，给被波纹掀到画面外的反射方向留余地。
//! 一张倒影只对一个水面高度成立，画面里有高低两片水时画两张。
use super::images::Images;
use super::looking::{uniform, Looking, PlanarCamera};
use super::seas::{SeaMap, Seas};
use super::turned::{turned, ROOM};
use crate::gpu_timer::GpuTimer;
use crate::view::{Rays, View};
use crate::voxel::VoxelRenderer;
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Vec3};
use wgpu::*;

/// 每边是场景的几分之几（放宽视野之前）。
const SCALE: f32 = 0.6;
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
    /// 以 `eye` 为原点。
    eye_proj: [f32; 16],
    rays: Rays,
    /// 倒过来的视点；`w` 是水面高度，没有这张倒影时是 `ABSENT`。
    eye: [f32; 4],
}

impl Seen {
    pub fn new(eye_proj: Mat4, rays: Rays, eye: Vec3, height: f32) -> Self {
        Self {
            eye_proj: eye_proj.to_cols_array(),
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
    /// 几个高度的水面：x 高度，y 波纹有多大。
    lively: [[f32; 4]; LEVELS],
    /// 镜头头顶的水：水面高度（不在水里时是 `ABSENT`）、天光、方块光、水色编号。
    sunk: [f32; 4],
    /// 各处的水有几成像海。
    seas: SeaMap,
}

pub(super) struct Planar {
    block: Buffer,
    images: Images,
    /// 两张倒影这一帧各照着哪个高度画。
    heights: [Option<f32>; 2],
    /// 各高度这一帧的波纹大小，和算它的时刻。
    lively: [[f32; 4]; LEVELS],
    then: f32,
    seas: Seas,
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
            seas: Seas::new(),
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
        self.seas.follow(&v.water.levels.open, [eye.x, eye.z]);
        self.heights = match v.water.sunk {
            _ if hidden => [None; 2],
            // 在水里只看得见头顶这一个水面。
            Some([surface, ..]) => [Some(surface), None],
            None => v.water.levels.choose(seen(), eye, self.heights),
        };
        let mut block = Block {
            lively: self.lively,
            sunk: v.water.sunk.unwrap_or([ABSENT, 0., 0., 0.]),
            seas: *self.seas.map,
            ..Block::zeroed()
        };
        block.seas.corner[2] = v.water.far.map_or(-ABSENT, |sea| sea.height);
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
        self.lively = v
            .water
            .levels
            .lively(seen, v.water.far)
            .map(|(height, want)| {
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
        let [solid, parts, frames] = &pipelines.planar;
        for (k, image) in water.planar.used() {
            let more = cubes.map(|draw| move |pass: &mut RenderPass<'_>| draw(pass, k));
            let more = more.as_ref().map(|f| f as &dyn Fn(&mut RenderPass<'_>));
            image.paint(self, encoder, [solid, parts, frames, light], shadow, more);
        }
        if let Some(t) = timer {
            t.mark(encoder, "planar");
        }
    }
}
