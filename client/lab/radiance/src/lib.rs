//! 实验：稀疏探针加分裂光线的间接光，做法参考公开论文 arXiv 2607.20384，代码自写。
//!
//! 每帧：为看得见的表面登记稀疏探针，从表面发射线并按命中距离分摊到各级，从远到近合并，
//! 折成六个轴向的受光；再在半分辨率下插值、跨帧累积成一张受光贴图，放大后叠到画面上。只加方块表面之间的反弹光和发光方块的光，
//! 天光仍由原来的着色器算。只依赖渲染器公开的 [`mw_graphics::effect`] 和
//! [`mw_graphics::grid`]。
#![warn(missing_docs)]

mod buffers;
mod feed;
mod pipelines;
mod screen;

pub use feed::Feed;

use buffers::{Buffers, Camera, Sun};
use glam::Vec3;
use mw_graphics::effect::{FrameInputs, GeometryInputs, SceneEffect, SceneInputs};
use mw_graphics::grid::VoxelGrid;
use pipelines::{Groups, Pipelines};
use screen::Screen;
use wgpu::{
    CommandEncoder, ComputePassDescriptor, Device, LoadOp, Operations, Queue,
    RenderPassColorAttachment, RenderPassDescriptor, StoreOp, TextureView,
};

/// 实验编号，和清单里的一致。
pub const ID: &str = "radiance-cascades";

/// 间接光通道。
pub struct Radiance {
    grid: VoxelGrid,
    buffers: Buffers,
    pipelines: Option<Pipelines>,
    feed: Feed,
    frame: u32,
    screen: Option<Screen>,
    previous: Option<Camera>,
    /// 本帧的结果已经交给打光。
    given: bool,
}

impl Radiance {
    /// 建网格和缓冲。区块数据经 `feed` 送进来。
    pub fn new(device: &Device, feed: Feed) -> Self {
        Self {
            grid: VoxelGrid::new(device),
            buffers: Buffers::new(device),
            pipelines: None,
            feed,
            frame: 0,
            screen: None,
            previous: None,
            given: false,
        }
    }
}

impl Radiance {
    /// 算出本帧的受光贴图，返回叠加到画面上还要用的管线和绑定组。
    fn compute(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        frame: &FrameInputs,
        depth: &TextureView,
        sun: Sun,
    ) -> Option<(&Pipelines, Groups)> {
        self.feed.drain(queue, &mut self.grid);
        if !self.pipelines.as_ref().is_some_and(|p| p.fits(frame)) {
            self.pipelines = Some(Pipelines::new(
                device,
                frame.samples,
                frame.format,
                frame.linear,
            ));
        }
        let p = self.pipelines.as_ref()?;
        self.frame = self.frame.wrapping_add(1);
        if !self.screen.as_ref().is_some_and(|s| s.fits(frame.size)) {
            self.screen = Some(Screen::new(device, frame.size));
        }
        let screen = self.screen.as_mut()?;
        screen.flip();
        let now = Camera::of(frame);
        let before = self.previous.replace(now).unwrap_or(now);
        let b = &self.buffers;
        b.begin(queue, encoder, frame, self.frame, before, sun);
        let groups = p.groups(device, b, &self.grid, depth, screen);
        // 登记按 2×2 一个点，射线按预算取更大的块。
        let pixels = frame.size.map(|v| v.div_ceil(2).div_ceil(8));
        let stride = buffers::stride(frame.size);
        let rays = frame.size.map(|v| v.div_ceil(stride).div_ceil(8));
        let half = screen.size().map(|v| v.div_ceil(8));
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("radiance"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&p.insert);
        pass.set_bind_group(0, &groups.insert, &[]);
        pass.dispatch_workgroups(pixels[0], pixels[1], 1);
        pass.set_pipeline(&p.args);
        pass.set_bind_group(0, &groups.args, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        pass.set_pipeline(&p.trace);
        pass.set_bind_group(0, &groups.trace, &[]);
        pass.dispatch_workgroups(rays[0], rays[1], 1);
        for level in 0..p.neighbors.len() {
            pass.set_pipeline(&p.neighbors[level]);
            pass.set_bind_group(0, &groups.neighbors[level], &[]);
            pass.dispatch_workgroups_indirect(&b.args, (3 + level as u64) * 12);
        }
        for level in (0..p.merge.len()).rev() {
            pass.set_pipeline(&p.merge[level]);
            pass.set_bind_group(0, &groups.merge[level], &[]);
            pass.dispatch_workgroups_indirect(&b.args, level as u64 * 12);
        }
        pass.set_pipeline(&p.irradiance);
        pass.set_bind_group(0, &groups.irradiance, &[]);
        pass.dispatch_workgroups_indirect(&b.args, 5 * 12);
        pass.set_pipeline(&p.resolve);
        pass.set_bind_group(0, &groups.resolve, &[]);
        pass.dispatch_workgroups(half[0], half[1], 1);
        drop(pass);
        b.keep(encoder);
        Some((p, groups))
    }
}

impl SceneEffect for Radiance {
    fn light(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        geometry: &GeometryInputs<'_>,
    ) {
        // 最高档：当帧算好交给打光着色器，不再往画面上叠。
        let main = geometry.daylight.main;
        let sun = Sun {
            toward: main.dir,
            up: main.light.max_element(),
            color: main.light,
            top: true,
        };
        let (frame, depth) = (&geometry.frame, geometry.depth);
        self.given = self
            .compute(device, queue, encoder, frame, depth, sun)
            .is_some();
    }

    fn indirect(&self) -> Option<&TextureView> {
        let screen = self.screen.as_ref().filter(|_| self.given);
        screen.map(Screen::current)
    }

    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
    ) {
        if std::mem::take(&mut self.given) {
            return;
        }
        let sun = Sun {
            toward: scene.sun,
            up: scene.daylight,
            color: Vec3::new(1.0, 0.95, 0.85) * scene.daylight,
            top: false,
        };
        let (frame, depth) = (&scene.frame, scene.depth);
        let Some((p, groups)) = self.compute(device, queue, encoder, frame, depth, sun) else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("radiance composite"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: scene.color,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&p.composite);
        pass.set_bind_group(0, &groups.composite, &[]);
        pass.draw(0..3, 0..1);
    }
}
