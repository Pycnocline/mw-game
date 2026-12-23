//! 自研的时域抗锯齿加放大，按方块世界定制，只用各后端都有的普通绘制，不依赖厂商库。
//!
//! 三步：[`prepare`](own/prepare.wgsl) 扩张运动信息，并用重投影矩阵算出每个表面上一帧该在的深度，
//! 与上一帧实际深度对照，判断旧画面能不能沿用；[`resolve`](own/resolve.wgsl) 把抖动样本累积进历史；
//! [`sharpen`](own/sharpen.wgsl) 锐化输出。比例为 1 时只起抗锯齿作用。
//!
//! 与通行做法的不同：样本按输出像素的方框计权，静止时等价于超采样；旧颜色要不要收紧，
//! 由低频亮度的长短两个均值是否拉开来决定，而不是每帧都按邻域硬裁。
mod step;

use super::{Guides, Inputs, Upscaler};
use crate::pipeline::Output;
use crate::targets::{texture, WIDE};
use bytemuck::{Pod, Zeroable};
use step::Step;

#[cfg(test)]
pub(super) fn shader_sources() -> Vec<(String, String)> {
    [
        ("own/prepare", include_str!("own/prepare.wgsl")),
        ("own/resolve", include_str!("own/resolve.wgsl")),
        ("own/sharpen", include_str!("own/sharpen.wgsl")),
    ]
    .map(|(name, body)| (name.to_owned(), step::assemble(body)))
    .into()
}
use wgpu::*;

/// 上一帧视线深度的格式。
const DEPTH_WAS: TextureFormat = TextureFormat::R32Float;

/// 布局与 `own/common.wgsl` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Params {
    world: [f32; 16],
    sizes: [f32; 4],
    jitter: [f32; 2],
    jitter_was: [f32; 2],
    near: f32,
    far: f32,
    linear: f32,
    reset: f32,
    sharpness: f32,
    pad: [f32; 3],
}

/// 轮换使用的两份历史之一。
struct Past {
    color: TextureView,
    trend: TextureView,
    depth: TextureView,
}

struct Images {
    prepared: TextureView,
    past: [Past; 2],
}

pub struct Own {
    device: Device,
    queue: Queue,
    linear: bool,
    params: Buffer,
    smooth: Sampler,
    no_exposure: TextureView,
    prepare: Step,
    resolve: Step,
    sharpen: Step,
    sizes: [[u32; 2]; 2],
    images: Images,
    /// 下一帧写哪一份历史。
    turn: usize,
    jitter_was: [f32; 2],
    /// 历史贴图是空的。
    empty: bool,
    /// 刚录的这一帧接得上前一帧。
    linked: bool,
}

impl Images {
    fn new(device: &Device, [render, display]: [[u32; 2]; 2]) -> Self {
        let image = |label, format, size| {
            let output = Output { format, samples: 1 };
            texture(device, label, size, output, TextureUsages::TEXTURE_BINDING)
                .create_view(&Default::default())
        };
        let past = || Past {
            color: image("own history", WIDE, display),
            trend: image("own trend", WIDE, display),
            depth: image("own depth", DEPTH_WAS, render),
        };
        Self {
            prepared: image("own motion", WIDE, render),
            past: [past(), past()],
        }
    }
}

impl Own {
    /// 设备缺什么；`None` 表示可用。只用普通绘制，除了老旧的 OpenGL 都行。
    pub fn missing(backend: Backend) -> Option<&'static str> {
        (backend == Backend::Gl).then_some("当前图形后端不支持超分")
    }

    /// 编译管线。校验、后端内部编译或显存错误在这里返回，不会留到正式画面。
    pub fn new(device: &Device, queue: &Queue, linear: bool) -> Result<Self, String> {
        crate::guarded(device, || {
            let sizes = [[1; 2]; 2];
            let one = Output {
                format: WIDE,
                samples: 1,
            };
            Self {
                device: device.clone(),
                queue: queue.clone(),
                linear,
                params: device.create_buffer(&BufferDescriptor {
                    label: Some("own upscale"),
                    size: size_of::<Params>() as u64,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                }),
                smooth: device.create_sampler(&SamplerDescriptor {
                    mag_filter: FilterMode::Linear,
                    min_filter: FilterMode::Linear,
                    ..Default::default()
                }),
                no_exposure: texture(
                    device,
                    "no exposure",
                    [1; 2],
                    one,
                    TextureUsages::TEXTURE_BINDING,
                )
                .create_view(&Default::default()),
                prepare: Step::new(
                    device,
                    "own prepare",
                    include_str!("own/prepare.wgsl"),
                    &[WIDE, DEPTH_WAS],
                ),
                resolve: Step::new(
                    device,
                    "own resolve",
                    include_str!("own/resolve.wgsl"),
                    &[WIDE, WIDE],
                ),
                sharpen: Step::new(
                    device,
                    "own sharpen",
                    include_str!("own/sharpen.wgsl"),
                    &[WIDE],
                ),
                sizes,
                images: Images::new(device, sizes),
                turn: 0,
                jitter_was: [0.; 2],
                empty: true,
                linked: false,
            }
        })
    }
}

impl Upscaler for Own {
    fn resize(&mut self, _: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.sizes = [render, display];
        self.images = Images::new(&self.device, self.sizes);
        self.empty = true;
        self.linked = false;
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let [[rw, rh], [dw, dh]] = self.sizes.map(|s| s.map(|v| v as f32));
        let params = Params {
            world: i.reprojection,
            sizes: [rw, rh, dw, dh],
            jitter: i.jitter,
            jitter_was: self.jitter_was,
            near: i.near,
            far: i.far,
            linear: f32::from(self.linear),
            reset: f32::from(i.reset || self.empty),
            sharpness: i.sharpness,
            pad: [0.; 3],
        };
        self.queue
            .write_buffer(&self.params, 0, bytemuck::bytes_of(&params));
        let view = |t: &Texture| t.create_view(&Default::default());
        let [color, depth, motion, reactive, result] =
            [i.color, i.depth, i.motion, i.reactive, i.result].map(view);
        let exposure = i.exposure.map(view);
        let exposure = exposure.as_ref().unwrap_or(&self.no_exposure);
        let (now, was) = (
            &self.images.past[self.turn],
            &self.images.past[1 - self.turn],
        );
        let prepared = &self.images.prepared;
        let params = || self.params.as_entire_binding();
        let image = BindingResource::TextureView;
        self.prepare.draw(
            &self.device,
            encoder,
            &[
                params(),
                image(&depth),
                image(&motion),
                image(&reactive),
                image(&was.depth),
            ],
            &[prepared, &now.depth],
        );
        self.resolve.draw(
            &self.device,
            encoder,
            &[
                params(),
                image(&color),
                image(prepared),
                image(&was.color),
                image(&was.trend),
                image(exposure),
                BindingResource::Sampler(&self.smooth),
            ],
            &[&now.color, &now.trend],
        );
        self.sharpen.draw(
            &self.device,
            encoder,
            &[params(), image(&now.color)],
            &[&result],
        );
        self.turn = 1 - self.turn;
        self.jitter_was = i.jitter;
        self.linked = !(i.reset || self.empty);
        self.empty = false;
        Ok(None)
    }

    fn guides(&self) -> Option<Guides<'_>> {
        // 录完已经换过手：`turn` 指的是上一帧那份，下一次录制才会覆盖它。
        self.linked.then(|| Guides {
            prepared: &self.images.prepared,
            past: &self.images.past[self.turn].depth,
            render: self.sizes[0],
        })
    }
}

#[cfg(test)]
mod tests;
