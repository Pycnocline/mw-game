//! 每帧的命令：先跑通用超分，再依次跑扩张、拼特征、各层卷积和合成。

use crate::buffers::{Buffers, Slot};
use crate::layout::Widths;
use mw_graphics::{Guides, UpscaleInputs as Inputs, Upscaler};
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct Frame {
    render: [u32; 2],
    display: [u32; 2],
    jitter: [f32; 2],
    near: f32,
    far: f32,
    reset: u32,
    pad: u32,
}

/// 卷积和缩小各步：(管线, 所在层, 权重, 输入, 第二路输入, 输出)。
pub(crate) struct Step {
    pub(crate) pipeline: ComputePipeline,
    pub(crate) level: usize,
    pub(crate) weights: Option<Buffer>,
    pub(crate) first: Slot,
    pub(crate) second: Option<Slot>,
    pub(crate) out: Slot,
}

/// 通用超分加修正网络。
pub struct Correct {
    pub(crate) device: Device,
    pub(crate) queue: Queue,
    pub(crate) general: Box<dyn Upscaler>,
    pub(crate) widths: Widths,
    pub(crate) dilate: ComputePipeline,
    pub(crate) features: ComputePipeline,
    pub(crate) steps: Vec<Step>,
    pub(crate) compose: ComputePipeline,
    pub(crate) head: Buffer,
    pub(crate) frame: Buffer,
    pub(crate) sizes: [Buffer; 3],
    pub(crate) images: Result<Buffers, String>,
    /// 这一帧写哪一份历史。
    pub(crate) turn: usize,
    pub(crate) primed: bool,
}

impl Correct {
    fn dispatch(
        &self,
        pass: &mut ComputePass<'_>,
        pipeline: &ComputePipeline,
        size: [u32; 2],
        resources: &[BindingResource<'_>],
    ) {
        let entries: Vec<_> = resources
            .iter()
            .enumerate()
            .map(|(binding, resource)| BindGroupEntry {
                binding: binding as u32,
                resource: resource.clone(),
            })
            .collect();
        let bindings = self.device.create_bind_group(&BindGroupDescriptor {
            label: Some("correction net"),
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &bindings, &[]);
        pass.dispatch_workgroups(size[0].div_ceil(8), size[1].div_ceil(8), 1);
    }
}

impl Upscaler for Correct {
    fn resize(&mut self, queue: &Queue, render: [u32; 2], display: [u32; 2]) {
        self.images = Err("修正网络尺寸变化".into());
        self.primed = false;
        if display
            .iter()
            .zip(render)
            .any(|(&d, r)| (r * 2).abs_diff(d) > 1)
        {
            self.images = Err("修正网络只支持 50% 渲染比例".into());
            return;
        }
        // 网络按恰好两倍训练，通用超分也放大到两倍；窗口边长为奇数时多出的一行最后裁掉。
        self.general.resize(queue, render, render.map(|v| v * 2));
        self.images = Buffers::new(&self.device, self.widths, render, display);
        if let Ok(images) = &self.images {
            for (level, buffer) in self.sizes.iter().enumerate() {
                let small = images.levels[(level + 1).min(2)];
                let at = images.levels[level];
                queue.write_buffer(buffer, 0, bytemuck::cast_slice(&[at, small]));
            }
        }
    }

    fn record(
        &mut self,
        encoder: &mut CommandEncoder,
        i: &Inputs<'_>,
    ) -> Result<Option<CommandBuffer>, String> {
        let images = self.images.as_ref().map_err(Clone::clone)?;
        let exposure = i.exposure.ok_or("修正网络要线性亮度和曝光")?;
        // 训练时通用结果不带锐化。
        let inputs = Inputs {
            result: &images.general,
            sharpness: 0.,
            ..*i
        };
        if self.general.record(encoder, &inputs)?.is_some() {
            return Err("通用超分用了单独的命令缓冲，接不上修正网络".into());
        }
        let reset = i.reset || !self.primed;
        let frame = Frame {
            render: images.render,
            display: images.display,
            jitter: i.jitter,
            near: i.near,
            far: i.far,
            reset: reset.into(),
            pad: 0,
        };
        self.queue
            .write_buffer(&self.frame, 0, bytemuck::bytes_of(&frame));
        let view = |t: &Texture| t.create_view(&Default::default());
        let [color, depth, motion, reactive, result, exposure, general] = [
            i.color,
            i.depth,
            i.motion,
            i.reactive,
            i.result,
            exposure,
            &images.general,
        ]
        .map(view);
        let (now, before) = (self.turn, 1 - self.turn);
        let history = [view(&images.history[before]), view(&images.history[now])];
        let texture = BindingResource::TextureView;
        let slot = |s| images.features(s).as_entire_binding();
        let common = || {
            [
                self.frame.as_entire_binding(),
                texture(&color),
                texture(&exposure),
                texture(&general),
            ]
        };
        let [render, ..] = images.levels;
        let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
            label: Some("correction net"),
            timestamp_writes: None,
        });
        self.dispatch(
            &mut pass,
            &self.dilate,
            render,
            &[
                self.frame.as_entire_binding(),
                texture(&depth),
                texture(&motion),
                images.fields[now].as_entire_binding(),
            ],
        );
        let mut bound = common().to_vec();
        bound.extend([
            texture(&reactive),
            texture(&history[0]),
            images.fields[now].as_entire_binding(),
            images.fields[before].as_entire_binding(),
            slot(Slot::Input),
        ]);
        self.dispatch(&mut pass, &self.features, render, &bound);
        for step in &self.steps {
            let size = self.sizes[step.level].as_entire_binding();
            match &step.weights {
                Some(weights) => {
                    let level = images.levels[step.level];
                    let second = step.second.unwrap_or(step.first);
                    let bound = [
                        size,
                        weights.as_entire_binding(),
                        slot(step.first),
                        slot(second),
                        slot(step.out),
                    ];
                    self.dispatch(&mut pass, &step.pipeline, level, &bound);
                }
                None => {
                    let small = images.levels[step.level + 1];
                    let bound = [size, slot(step.first), slot(step.out)];
                    self.dispatch(&mut pass, &step.pipeline, small, &bound);
                }
            }
        }
        let mut bound = common().to_vec();
        bound.extend([
            self.head.as_entire_binding(),
            slot(Slot::Y1),
            slot(Slot::Input),
            texture(&history[1]),
            texture(&result),
        ]);
        self.dispatch(&mut pass, &self.compose, render, &bound);
        drop(pass);
        self.turn = before;
        self.primed = true;
        Ok(None)
    }

    fn guides(&self) -> Option<Guides<'_>> {
        self.general.guides()
    }
}
