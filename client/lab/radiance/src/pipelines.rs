//! 各步的管线和绑定组。深度采样数和颜色格式变了才重建管线。
use crate::buffers::Buffers;
use crate::screen::Screen;
use mw_graphics::effect::FrameInputs;
use mw_graphics::grid::VoxelGrid;
use wgpu::*;

pub struct Pipelines {
    pub insert: ComputePipeline,
    pub trace: ComputePipeline,
    pub merge: [ComputePipeline; 3],
    pub irradiance: ComputePipeline,
    pub args: ComputePipeline,
    pub neighbors: [ComputePipeline; 2],
    pub resolve: ComputePipeline,
    pub composite: RenderPipeline,
    samples: u32,
    format: TextureFormat,
    linear: bool,
}

/// 一帧用的绑定组。
pub struct Groups {
    pub insert: BindGroup,
    pub trace: BindGroup,
    pub merge: [BindGroup; 3],
    pub irradiance: BindGroup,
    pub args: BindGroup,
    pub neighbors: [BindGroup; 2],
    pub resolve: BindGroup,
    pub composite: BindGroup,
}

const COMMON: &str = include_str!("shaders/common.wgsl");
const SURFACE: &str = include_str!("shaders/surface.wgsl");
const MARCH: &str = include_str!("shaders/march.wgsl");
const LOOKUP: &str = include_str!("shaders/lookup.wgsl");

fn depth_source(samples: u32) -> String {
    let kind = if samples > 1 {
        "texture_depth_multisampled_2d"
    } else {
        "texture_depth_2d"
    };
    format!(
        "@group(0) @binding(1) var depth: {kind};\n\
         fn depth_at(p: vec2<i32>) -> f32 {{ return textureLoad(depth, p, 0); }}\n"
    )
}

/// 各步拼好的着色器源码：登记、追踪、合并、受光、屏幕累积、叠加、派发大小、查邻居。
pub fn sources(samples: u32) -> [String; 8] {
    let depth = depth_source(samples);
    let depth = depth.as_str();
    let join = |parts: &[&str]| parts.concat();
    [
        join(&[COMMON, depth, SURFACE, include_str!("shaders/insert.wgsl")]),
        join(&[
            COMMON,
            depth,
            SURFACE,
            MARCH,
            LOOKUP,
            include_str!("shaders/trace.wgsl"),
        ]),
        join(&[COMMON, include_str!("shaders/merge.wgsl")]),
        join(&[COMMON, include_str!("shaders/irradiance.wgsl")]),
        join(&[
            COMMON,
            depth,
            SURFACE,
            LOOKUP,
            include_str!("shaders/resolve.wgsl"),
        ]),
        join(&[
            COMMON,
            depth,
            SURFACE,
            MARCH,
            include_str!("shaders/composite.wgsl"),
        ]),
        join(&[COMMON, include_str!("shaders/args.wgsl")]),
        join(&[COMMON, LOOKUP, include_str!("shaders/neighbors.wgsl")]),
    ]
}

fn module(device: &Device, source: &str) -> ShaderModule {
    device.create_shader_module(ShaderModuleDescriptor {
        label: Some("radiance"),
        source: ShaderSource::Wgsl(source.into()),
    })
}

fn compute(device: &Device, module: &ShaderModule, constants: &[(&str, f64)]) -> ComputePipeline {
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("radiance"),
        layout: None,
        module,
        entry_point: Some("main"),
        compilation_options: PipelineCompilationOptions {
            constants,
            ..Default::default()
        },
        cache: None,
    })
}

/// 叠加管线只改颜色不改透明度：线性画面相加，显示编码的画面用滤色。
fn composite(
    device: &Device,
    module: &ShaderModule,
    format: TextureFormat,
    linear: bool,
) -> RenderPipeline {
    let blend = BlendState {
        color: BlendComponent {
            src_factor: if linear {
                BlendFactor::One
            } else {
                BlendFactor::OneMinusDst
            },
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
        alpha: BlendComponent {
            src_factor: BlendFactor::Zero,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        },
    };
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("radiance composite"),
        layout: None,
        vertex: VertexState {
            module,
            entry_point: Some("corner"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(FragmentState {
            module,
            entry_point: Some("add"),
            compilation_options: PipelineCompilationOptions {
                constants: &[("LINEAR", f64::from(u8::from(linear)))],
                ..Default::default()
            },
            targets: &[Some(ColorTargetState {
                format,
                blend: Some(blend),
                write_mask: ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview_mask: None,
        cache: None,
    })
}

impl Pipelines {
    pub fn new(device: &Device, samples: u32, format: TextureFormat, linear: bool) -> Self {
        let [insert, trace, merge, irradiance, resolve, add, args, neighbors] =
            sources(samples).map(|s| module(device, &s));
        Self {
            insert: compute(device, &insert, &[]),
            trace: compute(device, &trace, &[]),
            merge: [0., 1., 2.].map(|level| compute(device, &merge, &[("LEVEL", level)])),
            irradiance: compute(device, &irradiance, &[]),
            resolve: compute(device, &resolve, &[]),
            args: compute(device, &args, &[]),
            neighbors: [0., 1.].map(|level| compute(device, &neighbors, &[("LEVEL", level)])),
            composite: composite(device, &add, format, linear),
            samples,
            format,
            linear,
        }
    }

    pub fn fits(&self, scene: &FrameInputs) -> bool {
        self.samples == scene.samples && self.format == scene.format && self.linear == scene.linear
    }

    pub fn groups(
        &self,
        device: &Device,
        b: &Buffers,
        grid: &VoxelGrid,
        depth: &TextureView,
        screen: &Screen,
    ) -> Groups {
        let resource = |binding: u32| -> BindingResource<'_> {
            match binding {
                0 => b.uniforms.as_entire_binding(),
                1 => BindingResource::TextureView(depth),
                2 => b.keys.as_entire_binding(),
                3 => b.values.as_entire_binding(),
                4 => b.counters.as_entire_binding(),
                5 => b.probes.as_entire_binding(),
                6 => grid.slots().as_entire_binding(),
                7 => grid.cells().as_entire_binding(),
                8 => b.bins.as_entire_binding(),
                9 => b.previous.as_entire_binding(),
                10 => b.was.as_entire_binding(),
                11 => b.merged.as_entire_binding(),
                13 => BindingResource::TextureView(screen.previous()),
                14 => BindingResource::TextureView(screen.current()),
                // 叠加时读的是本帧写好的那张。
                15 => BindingResource::TextureView(screen.current()),
                16 => b.near.as_entire_binding(),
                17 => b.args.as_entire_binding(),
                18 => grid.materials().as_entire_binding(),
                _ => b.lit.as_entire_binding(),
            }
        };
        // 自动推导的布局只含各步实际用到的绑定，清单要逐一对上。
        let group = |layout: BindGroupLayout, bindings: &[u32]| {
            let entries: Vec<_> = bindings
                .iter()
                .map(|&binding| BindGroupEntry {
                    binding,
                    resource: resource(binding),
                })
                .collect();
            device.create_bind_group(&BindGroupDescriptor {
                label: Some("radiance"),
                layout: &layout,
                entries: &entries,
            })
        };
        let of =
            |p: &ComputePipeline, bindings: &[u32]| group(p.get_bind_group_layout(0), bindings);
        Groups {
            insert: of(&self.insert, &[0, 1, 2, 3, 4, 5]),
            trace: of(&self.trace, &[0, 1, 2, 3, 6, 7, 8, 9, 10, 18]),
            merge: [0, 1, 2].map(|i| of(&self.merge[i], &[5, 8, 11, 16])),
            args: of(&self.args, &[4, 17]),
            neighbors: [0, 1].map(|i| of(&self.neighbors[i], &[2, 3, 5, 16])),
            irradiance: of(&self.irradiance, &[5, 9, 10, 11, 12]),
            resolve: of(&self.resolve, &[0, 1, 2, 3, 12, 13, 14]),
            composite: group(
                self.composite.get_bind_group_layout(0),
                &[0, 1, 6, 7, 15, 18],
            ),
        }
    }
}

#[cfg(test)]
mod shader_tests {
    use mw_graphics::shader_check::{unlisted, validate};
    use std::path::Path;

    #[test]
    fn every_shader_is_valid() {
        let sources: Vec<String> = [1, 4].into_iter().flat_map(super::sources).collect();
        for (i, source) in sources.iter().enumerate() {
            validate(source).unwrap_or_else(|e| panic!("第 {i} 份：\n{e}"));
        }
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let missing = unlisted(&src, &sources).expect("读源码目录");
        assert!(
            missing.is_empty(),
            "这些着色器没有登记到清单里：{missing:?}"
        );
    }
}
