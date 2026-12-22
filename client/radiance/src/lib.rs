//! 最高档的光追全局光照：阳光、天光和灯光照到方块上，再弹到别的方块上。
//!
//! 稀疏探针加分裂光线，做法参考公开论文 arXiv 2607.20384，代码自写，不用硬件光追。每帧：为看得见的
//! 表面登记稀疏探针，从表面往体素网格里发射线，按命中距离分摊到各级，从远到近合并，折成六个轴向的受光；
//! 再在缩小的画面上插值、跨帧累积成一张受光贴图，经 [`SceneEffect::indirect`] 交给打光着色器。
//! 上一帧的结果会加到这一帧的命中点上，所以光能弹很多次。
//!
//! 只依赖渲染器公开的 [`mw_graphics::effect`] 和 [`mw_graphics::grid`]。
#![warn(missing_docs)]

mod buffers;
mod detail;
mod pipelines;
mod screen;

pub use detail::Detail;

use buffers::{Buffers, Camera};
use mw_graphics::effect::{GeometryInputs, SceneEffect};
use pipelines::Pipelines;
use screen::Screen;
use wgpu::{CommandEncoder, ComputePassDescriptor, Device, Queue, TextureView};

/// 附加通道的名字，也是计时面板里的那一行。
pub const ID: &str = "global light";

/// 间接光通道。
pub struct Radiance {
    detail: Detail,
    buffers: Buffers,
    pipelines: Pipelines,
    frame: u32,
    screen: Option<Screen>,
    previous: Option<Camera>,
    /// 本帧有没有算出来。
    given: bool,
}

impl Radiance {
    /// 建缓冲和管线。体素网格由渲染器持有，装配入口往里写。
    pub fn new(device: &Device, detail: Detail) -> Self {
        Self {
            detail: detail.sane(),
            buffers: Buffers::new(device),
            pipelines: Pipelines::new(device),
            frame: 0,
            screen: None,
            previous: None,
            given: false,
        }
    }
}

impl SceneEffect for Radiance {
    fn needs_grid(&self) -> bool {
        true
    }

    fn light(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        geometry: &GeometryInputs<'_>,
    ) {
        self.given = false;
        let Some(grid) = geometry.grid else { return };
        let (frame, detail) = (&geometry.frame, self.detail);
        let fits = |s: &Screen| s.fits(frame.size, detail.shrink);
        if !self.screen.as_ref().is_some_and(fits) {
            self.screen = Some(Screen::new(device, frame.size, detail.shrink));
        }
        let Some(screen) = &mut self.screen else {
            return;
        };
        screen.flip();
        self.frame = self.frame.wrapping_add(1);
        let now = Camera::of(frame);
        let before = self.previous.replace(now).unwrap_or(now);
        let before = before.seen_from(frame.origin);
        let (b, p) = (&self.buffers, &self.pipelines);
        b.begin(queue, encoder, geometry, (self.frame, before), detail);
        let groups = p.groups(device, b, grid, geometry.depth, screen);
        // 登记按 2×2 一个点，射线按预算取更大的块。
        let pixels = frame.size.map(|v| v.div_ceil(2).div_ceil(8));
        let stride = buffers::stride(frame.size, detail.rays);
        let rays = frame.size.map(|v| v.div_ceil(stride).div_ceil(8));
        let small = screen.size().map(|v| v.div_ceil(8));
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
        pass.dispatch_workgroups(small[0], small[1], 1);
        drop(pass);
        b.keep(encoder);
        self.given = true;
    }

    fn indirect(&self) -> Option<&TextureView> {
        let screen = self.screen.as_ref().filter(|_| self.given);
        screen.map(Screen::current)
    }
}
