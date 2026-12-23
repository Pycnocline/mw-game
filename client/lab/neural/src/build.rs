//! 装权重、编译管线，排好各层的先后。

use crate::buffers::Slot;
use crate::record::{Correct, Frame, Step};
use crate::{layout, shaders, Weights};
use mw_graphics::General;
use wgpu::util::{BufferInitDescriptor, DeviceExt};
use wgpu::*;

fn pipeline(device: &Device, source: String) -> ComputePipeline {
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("correction net"),
        source: ShaderSource::Wgsl(source.into()),
    });
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("correction net"),
        layout: None,
        module: &module,
        entry_point: Some("main"),
        compilation_options: Default::default(),
        cache: None,
    })
}

impl Correct {
    /// 装权重、编译管线。`linear` 是场景颜色是不是线性亮度，`general` 是引擎备好的通用超分。
    pub fn new(
        device: &Device,
        queue: &Queue,
        weights: &Weights,
        linear: bool,
        general: General,
    ) -> Result<Self, String> {
        if !linear {
            return Err("修正网络要高档或最高档光影".into());
        }
        let general = general.map_err(|why| format!("要靠通用超分打底，这里用不了：{why}"))?;
        let (widths, convs) = layout::load(weights)?;
        let [a, b, _] = widths.0;
        let upload = |data: &[f32]| {
            device.create_buffer_init(&BufferInitDescriptor {
                label: Some("correction weights"),
                contents: bytemuck::cast_slice(data),
                usage: BufferUsages::STORAGE,
            })
        };
        let mut convs = convs.into_iter();
        let mut conv = |level, split: Option<usize>, first, second, out| {
            let layer = convs.next().expect("层数由权重读取保证");
            let split = split.unwrap_or(layer.inputs);
            Step {
                pipeline: pipeline(device, shaders::conv(&layer, split, true)),
                level,
                weights: Some(upload(&layer.data)),
                first,
                second,
                out,
            }
        };
        let pool = |level, channels, first, out| Step {
            pipeline: pipeline(device, shaders::pool(channels)),
            level,
            weights: None,
            first,
            second: None,
            out,
        };
        use Slot::*;
        let steps = vec![
            conv(0, None, Input, None, A),
            conv(0, None, A, None, X1),
            pool(0, a, X1, P1),
            conv(1, None, P1, None, T2),
            conv(1, None, T2, None, X2),
            pool(1, b, X2, P2),
            conv(2, None, P2, None, T3),
            conv(2, None, T3, None, X3),
            conv(1, Some(b), X2, Some(X3), T2),
            conv(1, None, T2, None, Y2),
            conv(0, Some(a), X1, Some(Y2), A),
            conv(0, None, A, None, Y1),
        ];
        let head = upload(&convs.next().expect("末层").data);
        let uniform = |size| {
            device.create_buffer(&BufferDescriptor {
                label: Some("correction frame"),
                size,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Ok(Self {
            device: device.clone(),
            queue: queue.clone(),
            general,
            widths,
            dilate: pipeline(device, shaders::dilate()),
            features: pipeline(device, shaders::features()),
            steps,
            compose: pipeline(device, shaders::compose(widths)),
            head,
            frame: uniform(size_of::<Frame>() as u64),
            sizes: [uniform(16), uniform(16), uniform(16)],
            images: Err("修正网络还没有设置尺寸".into()),
            turn: 0,
            primed: false,
        })
    }
}
