//! 实验性两倍时域重建。依次写低分历史、计算观测、执行滤波器和历史融合门。
//! 只从渲染器已有的颜色和几何通道取样，不访问场景或界面，也不读回到处理器。
mod resources;
mod weights;

use super::{Inputs, Upscaler};
use crate::voxel::surface_array::guarded;
use bytemuck::{Pod, Zeroable};
use resources::Images;
use weights::Weights;
use wgpu::*;

pub(super) fn sources() -> [(String, String); 3] {
    let globals = include_str!("ai/globals.wgsl");
    let common = include_str!("ai/common.wgsl");
    [
        (
            "upscale ai store".into(),
            [globals, include_str!("ai/store.wgsl")].concat(),
        ),
        (
            "upscale ai sample".into(),
            [
                globals,
                common,
                include_str!("ai/sample.wgsl"),
                include_str!("ai/moving.wgsl"),
                include_str!("ai/still.wgsl"),
            ]
            .concat(),
        ),
        (
            "upscale ai reconstruct".into(),
            [
                globals,
                common,
                include_str!("ai/output.wgsl"),
                include_str!("ai/network.wgsl"),
            ]
            .concat(),
        ),
    ]
}

/// 与 globals.wgsl 逐项相符。
#[repr(C)]
#[derive(Clone, Copy, Default, Pod, Zeroable)]
struct Globals {
    size: [u32; 4],
    state: [u32; 4],
    planes: [f32; 4],
    poses: [[f32; 8]; 12],
}

impl Globals {
    /// 机位静止时递推统计，开始走动只继承最近的低分帧，停下时重新预热。
    fn advance(&mut self, input: &Inputs<'_>, reset: bool) {
        let [length, age, was, slot] = self.state;
        let moving = !reset && input.moving;
        let stopped = !reset && was != 0 && !moving;
        let age = if reset || (moving && was == 0) {
            0
        } else if stopped {
            1
        } else {
            age.saturating_add(1)
        };
        let length = if moving { (length + 1).min(12) } else { 1 };
        self.state = [length, age, u32::from(moving), (slot + 1) % 12];
        self.planes = [
            input.near,
            input.far,
            f32::from(input.exposure.is_some()),
            f32::from(stopped),
        ];
        self.poses.rotate_right(1);
        let [x, y] = input.jitter;
        let r = input.reprojection;
        self.poses[0] = [x, y, f32::from(moving), 0., r[3], r[7], r[11], r[15]];
    }
}

pub(super) struct Ai {
    device: Device,
    queue: Queue,
    linear: bool,
    params: Buffer,
    globals: Globals,
    fovy: f32,
    weights: Weights,
    passes: [ComputePipeline; 3],
    images: Result<Images, String>,
}

impl Ai {
    pub fn new(device: &Device, queue: &Queue, linear: bool) -> Result<Self, String> {
        let weights = Weights::load(device)?;
        guarded(device, || Self {
            device: device.clone(),
            queue: queue.clone(),
            linear,
            params: device.create_buffer(&BufferDescriptor {
                label: Some("upscale ai camera"),
                size: size_of::<Globals>() as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            globals: Globals::default(),
            fovy: 0.,
            weights,
            passes: sources().map(|(name, source)| {
                let module = device.create_shader_module(ShaderModuleDescriptor {
                    label: Some(&name),
                    source: ShaderSource::Wgsl(source.into()),
                });
                device.create_compute_pipeline(&ComputePipelineDescriptor {
                    label: Some(&name),
                    layout: None,
                    module: &module,
                    entry_point: Some("main"),
                    compilation_options: Default::default(),
                    cache: None,
                })
            }),
            images: Err("实验超分还没有设置尺寸".into()),
        })
    }

    fn dispatch(
        &self,
        encoder: &mut CommandEncoder,
        index: usize,
        groups: [u32; 2],
        resources: &[BindingResource<'_>],
    ) {
        let pipeline = &self.passes[index];
        let entries: Vec<_> = resources
            .iter()
            .enumerate()
            .map(|(binding, resource)| BindGroupEntry {
                binding: binding as u32,
                resource: resource.clone(),
            })
            .collect();
        let bindings = self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("upscale ai"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("upscale ai"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(groups[0], groups[1], 1);
    }
}

impl Upscaler for Ai {
    fn resize(&mut self, _: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.images = Err("实验超分尺寸变化".into());
        self.globals = Globals {
            size: [render[0], render[1], display[0], display[1]],
            ..Default::default()
        };
        self.images = Images::new(&self.device, render, display);
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let images = self.images.as_ref().map_err(Clone::clone)?;
        if self.linear != i.exposure.is_some() {
            return Err("实验超分的曝光与场景格式不符".into());
        }
        let reset = i.reset
            || self.globals.state[0] == 0
            || self.fovy != i.fovy
            || self.globals.planes[..2] != [i.near, i.far];
        self.globals.advance(i, reset);
        self.fovy = i.fovy;
        self.queue
            .write_buffer(&self.params, 0, bytemuck::bytes_of(&self.globals));
        let [rw, rh, w, h] = self.globals.size;
        let [color, depth, motion, mask, result] =
            [i.color, i.depth, i.motion, i.reactive, i.result]
                .map(|t| t.create_view(&Default::default()));
        let exposure = i.exposure.map(|t| t.create_view(&Default::default()));
        let params = || self.params.as_entire_binding();
        let view = BindingResource::TextureView;
        let levels = || images.levels.as_entire_binding();
        self.dispatch(
            encoder,
            0,
            [rw.div_ceil(8), rh.div_ceil(8)],
            &[
                params(),
                view(&color),
                view(&depth),
                view(&motion),
                view(&mask),
                view(exposure.as_ref().unwrap_or(&color)),
                view(&images.frames),
                levels(),
            ],
        );
        self.dispatch(
            encoder,
            1,
            [w.div_ceil(8), h.div_ceil(8)],
            &[
                params(),
                view(&images.frames),
                levels(),
                images.fixed.as_entire_binding(),
                view(&images.features),
            ],
        );
        let filter = &self.weights.filters[self.globals.state[2] as usize];
        self.dispatch(
            encoder,
            2,
            [w.div_ceil(8), h.div_ceil(4)],
            &[
                params(),
                view(&images.features),
                levels(),
                images.past.as_entire_binding(),
                view(&result),
                filter.as_entire_binding(),
                self.weights.gate.as_entire_binding(),
            ],
        );
        Ok(None)
    }
}

#[cfg(test)]
mod tests;
