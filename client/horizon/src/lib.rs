//! 超远视距：把加载范围之外的地形存成高度场，在显卡上逐像素追踪。
//!
//! 逐级最大值跳过空处的做法出自公开论文《Maximum mipmaps for fast, accurate, and scalable
//! dynamic height field rendering》（I3D 2008），代码自写。只画近处地形没画到的像素，
//! 所以不改近处画面。只依赖渲染器公开的 [`mw_graphics::effect`]；地形数据由桌面端喂入。
#![warn(missing_docs)]

mod field;
mod mirror;
mod pipeline;
mod textures;

pub use field::{Bed, Cell, Field, CELL, REACH, SIZE};
pub use pipeline::source;

use bytemuck::Zeroable;
use glam::Vec3;
use mirror::Mirrors;
use mw_graphics::effect::{
    FarSea, FrameInputs, GeometryInputs, MirrorView, SceneEffect, SceneInputs,
};
use pipeline::{Pipeline, Uniforms};
use std::cell::RefCell;
use std::rc::Rc;
use textures::Textures;
use wgpu::*;

/// 画多远、多细、花多少。降档时改这里。
#[derive(Clone, Copy, Debug)]
pub struct Detail {
    /// 画到离中心多远（方块），超出只接着画海面。
    pub reach: f32,
    /// 追踪停在高度场的第几层：0 按 [`CELL`] 一格，每加一层边长翻倍。
    pub coarse: u32,
    /// 每个像素最多走几步。
    pub steps: u32,
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            reach: REACH * 0.94,
            coarse: 0,
            steps: 320,
        }
    }
}

/// 不画倒影时水面高度填这个。
const ABSENT: f32 = -1e6;

/// 通道在渲染器里的名字，也是实验清单里的编号。
pub const ID: &str = "far-horizon";

/// 桌面端往里放东西：新算好的远景，以及开始追踪的距离和雾。
#[derive(Default)]
pub struct Inbox {
    /// 待上传的远景。
    pub field: Option<Field>,
    /// 近处地形覆盖到的水平距离（方块）。
    pub near: f32,
    /// 海面高度，与近处画出来的水面相同。
    pub sea: f32,
    /// 近处地形往下覆盖到的高度，再低的地面由远景画；没有值表示一直到底。
    pub floor: Option<f32>,
    /// 雾起和雾满的距离，和近处地形一致。
    pub fog: [f32; 2],
    /// 画多远、多细。
    pub detail: Detail,
}

/// 与实现方共享的收件箱。
pub type Feed = Rc<RefCell<Inbox>>;

/// 这一帧画到哪里。
enum Target<'a> {
    /// 场景画完后叠在天空像素上，读场景深度。
    Over(&'a TextureView),
    /// 最高档画进场景通道。
    Scene,
}

/// 远景通道。
pub struct Horizon {
    feed: Feed,
    textures: Textures,
    uniforms: Buffer,
    pipeline: Option<Pipeline>,
    unsupported: Option<(u32, TextureFormat, bool)>,
    /// 最高档本帧备好的绑定组；有它时画进场景通道，不再事后叠加。
    ready: Option<BindGroup>,
    /// 最高档本帧的全局量，画倒影时只换相机。
    now: Uniforms,
    mirrors: Mirrors,
}

impl Horizon {
    /// 建贴图和缓冲。数据经 `feed` 送进来。
    pub fn new(device: &Device, feed: Feed) -> Self {
        Self {
            feed,
            textures: Textures::new(device),
            uniforms: device.create_buffer(&BufferDescriptor {
                label: Some("horizon frame"),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            pipeline: None,
            unsupported: None,
            ready: None,
            now: Uniforms::zeroed(),
            mirrors: Mirrors::default(),
        }
    }

    /// 上传远景、写全局量、备好管线和绑定组。没有数据时返回 `None`。
    fn bind(
        &mut self,
        device: &Device,
        queue: &Queue,
        frame: &FrameInputs,
        target: Target<'_>,
        light: [Vec3; 4],
    ) -> Option<BindGroup> {
        let mut inbox = self.feed.borrow_mut();
        if let Some(field) = inbox.field.take() {
            self.textures.set(queue, &field);
        }
        let (origin, top) = self.textures.loaded?;
        let on_top = matches!(target, Target::Scene);
        let key = (frame.samples, frame.format, on_top);
        if self.unsupported == Some(key) {
            return None;
        }
        let fits = |p: &Pipeline| {
            p.top == on_top && p.samples == frame.samples && p.format == frame.format
        };
        if !self.pipeline.as_ref().is_some_and(fits) {
            match mw_graphics::guarded(device, || {
                Pipeline::new(device, frame.samples, frame.format, on_top)
            }) {
                Ok(made) => self.pipeline = Some(made),
                Err(e) => {
                    eprintln!("超远视距管线不可用，已跳过：{e}");
                    self.unsupported = Some(key);
                    self.pipeline = None;
                    return None;
                }
            }
        }
        let p = self.pipeline.as_ref()?;
        let linear = frame.linear || frame.format.is_srgb();
        let [toward, main, up, side] = light;
        let uniforms = Uniforms {
            inv_eye_proj: frame.eye_proj.inverse().to_cols_array_2d(),
            eye: frame.eye.extend(inbox.near).to_array(),
            sun: toward.extend(frame.daylight).to_array(),
            field: [
                (origin[0] - frame.origin[0]) as f32,
                (origin[1] - frame.origin[1]) as f32,
                CELL as f32,
                top,
            ],
            fog: [inbox.fog[0], inbox.fog[1], f32::from(u8::from(linear)), 0.],
            eye_proj: frame.eye_proj.to_cols_array_2d(),
            sky_up: up.extend(frame.size[0] as f32).to_array(),
            sky_side: side.extend(frame.size[1] as f32).to_array(),
            main_light: main.extend(ABSENT).to_array(),
            detail: {
                let d = inbox.detail;
                let reach = d.reach.min(REACH * 0.98) / CELL as f32;
                let floor = inbox.floor.unwrap_or(-1e6);
                [reach, d.coarse.min(6) as f32, d.steps as f32, floor]
            },
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        self.now = uniforms;
        Some(self.group(device, p, &self.uniforms, target))
    }

    fn group(
        &self,
        device: &Device,
        p: &Pipeline,
        frame: &Buffer,
        target: Target<'_>,
    ) -> BindGroup {
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        let height = BindingResource::TextureView(&self.textures.height_view);
        let color = BindingResource::TextureView(&self.textures.color_view);
        let mut entries = vec![
            entry(0, frame.as_entire_binding()),
            entry(2, height),
            entry(3, color),
        ];
        match target {
            Target::Over(depth) => entries.push(entry(1, BindingResource::TextureView(depth))),
            Target::Scene => {
                let maps = [&self.textures.bed_view, &self.textures.water_view];
                for (binding, map) in (4..).zip(maps) {
                    entries.push(entry(binding, BindingResource::TextureView(map)));
                }
            }
        }
        device.create_bind_group(&BindGroupDescriptor {
            label: Some("horizon"),
            layout: &p.pipeline.get_bind_group_layout(0),
            entries: &entries,
        })
    }
}

impl SceneEffect for Horizon {
    fn light(
        &mut self,
        device: &Device,
        queue: &Queue,
        _encoder: &mut CommandEncoder,
        geometry: &GeometryInputs<'_>,
    ) {
        let day = geometry.daylight;
        let side = [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z]
            .into_iter()
            .map(|n| day.sky_on(n))
            .sum::<Vec3>()
            / 4.;
        let main = day.main_on_average();
        let light = [day.main.dir, main, day.sky_on(Vec3::Y), side];
        self.ready = self.bind(device, queue, &geometry.frame, Target::Scene, light);
    }

    fn far_sea(&self) -> Option<FarSea> {
        let inbox = self.feed.borrow();
        // 刚送来、这一帧才上传的也算。
        let area = inbox.field.as_ref().map_or(self.textures.wet, |f| f.wet);
        let height = inbox.sea;
        (area > 0.).then_some(FarSea { height, area })
    }

    fn draw(&self, pass: &mut RenderPass<'_>) {
        if let (Some(p), Some(group)) = (&self.pipeline, &self.ready) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn mirror(&mut self, device: &Device, queue: &Queue, views: &[MirrorView]) -> bool {
        self.mirror_all(device, queue, views)
    }

    fn draw_mirrored(&self, pass: &mut RenderPass<'_>, index: usize) {
        if let Some((p, group)) = self.pipeline.as_ref().zip(self.mirrors.group(index)) {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.draw(0..3, 0..1);
        }
    }

    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
    ) {
        if self.ready.take().is_some() {
            return;
        }
        let light = [scene.sun, Vec3::ZERO, Vec3::ZERO, Vec3::ZERO];
        let target = Target::Over(scene.depth);
        let Some(group) = self.bind(device, queue, &scene.frame, target, light) else {
            return;
        };
        let Some(p) = &self.pipeline else {
            return;
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("horizon"),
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
        pass.set_pipeline(&p.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}
