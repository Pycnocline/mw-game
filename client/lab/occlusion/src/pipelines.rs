//! 计算管线和每帧的绑定组。缓冲会换新，绑定组就地现建，数量固定且很少。
use crate::buffers::{Buffers, Level};
use mw_graphics::voxel::cull::CullDepth;
use wgpu::*;

pub struct Pipelines {
    pub first: ComputePipeline,
    pub test: ComputePipeline,
    pub down: ComputePipeline,
    single: ComputePipeline,
    multi: ComputePipeline,
}

fn module(device: &Device, label: &str, source: String) -> ShaderModule {
    device.create_shader_module(ShaderModuleDescriptor {
        label: Some(label),
        source: ShaderSource::Wgsl(source.into()),
    })
}

fn pipeline(device: &Device, module: &ShaderModule, entry: &str) -> ComputePipeline {
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some(entry),
        layout: None,
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        cache: None,
    })
}

/// 第 0 层的着色器按深度贴图是否多重采样分两份。
pub fn pyramid_source(multisampled: bool) -> String {
    let (kind, load) = if multisampled {
        (
            "texture_depth_multisampled_2d",
            "var far = 0.0;\n    for (var s = 0; s < i32(textureNumSamples(depth)); s++) {\n        far = max(far, textureLoad(depth, p, s));\n    }\n    return far;",
        )
    } else {
        ("texture_depth_2d", "return textureLoad(depth, p, 0);")
    };
    format!(
        "{}\n@group(0) @binding(2) var depth: {kind};\nfn source(p: vec2<i32>) -> f32 {{\n    {load}\n}}\n{}",
        include_str!("shaders/pyramid.wgsl"),
        include_str!("shaders/reduce.wgsl"),
    )
}

/// 不随深度贴图类型变的三份：剔除、第一遍、逐级缩小。
pub fn fixed_sources() -> [String; 3] {
    [
        include_str!("shaders/cull.wgsl").into(),
        include_str!("shaders/first.wgsl").into(),
        concat!(
            include_str!("shaders/pyramid.wgsl"),
            include_str!("shaders/down.wgsl")
        )
        .into(),
    ]
}

fn group(
    device: &Device,
    of: &ComputePipeline,
    entries: &[(u32, BindingResource<'_>)],
) -> BindGroup {
    let entries: Vec<_> = entries
        .iter()
        .map(|(binding, resource)| BindGroupEntry {
            binding: *binding,
            resource: resource.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &of.get_bind_group_layout(0),
        entries: &entries,
    })
}

fn level_binding(buffer: &Buffer) -> BindingResource<'_> {
    BindingResource::Buffer(BufferBinding {
        buffer,
        offset: 0,
        size: BufferSize::new(std::mem::size_of::<Level>() as u64),
    })
}

impl Pipelines {
    pub fn new(device: &Device) -> Self {
        let [cull, first, down] = fixed_sources();
        let cull = module(device, "occlusion cull", cull);
        let first = module(device, "occlusion first", first);
        let down = module(device, "occlusion down", down);
        let single = module(device, "occlusion reduce", pyramid_source(false));
        let multi = module(device, "occlusion reduce msaa", pyramid_source(true));
        Self {
            first: pipeline(device, &first, "first"),
            test: pipeline(device, &cull, "test"),
            down: dynamic_pipeline(device, &down, None),
            single: dynamic_pipeline(device, &single, Some(false)),
            multi: dynamic_pipeline(device, &multi, Some(true)),
        }
    }

    pub fn reduce(&self, samples: u32) -> &ComputePipeline {
        if samples > 1 {
            &self.multi
        } else {
            &self.single
        }
    }

    pub fn first_group(&self, device: &Device, b: &Buffers) -> BindGroup {
        group(
            device,
            &self.first,
            &[
                (0, b.params.as_entire_binding()),
                (1, b.commands.as_entire_binding()),
                (2, b.visible.as_entire_binding()),
                (3, b.first.as_entire_binding()),
            ],
        )
    }

    /// 返回 (第 0 层用的, 其余层用的)。
    pub fn pyramid_groups(
        &self,
        device: &Device,
        b: &Buffers,
        depth: &CullDepth<'_>,
    ) -> (BindGroup, BindGroup) {
        let level = || (0, level_binding(&b.level_info));
        let pyramid = || (1, b.pyramid.as_entire_binding());
        let reduce = group(
            device,
            self.reduce(depth.samples),
            &[
                level(),
                pyramid(),
                (2, BindingResource::TextureView(depth.view)),
            ],
        );
        (reduce, group(device, &self.down, &[level(), pyramid()]))
    }

    pub fn test_group(&self, device: &Device, b: &Buffers, origins: &Buffer) -> BindGroup {
        group(
            device,
            &self.test,
            &[
                (0, b.params.as_entire_binding()),
                (1, b.first.as_entire_binding()),
                (2, b.visible.as_entire_binding()),
                (3, b.second.as_entire_binding()),
                (4, origins.as_entire_binding()),
                (5, b.pyramid.as_entire_binding()),
            ],
        )
    }
}

/// 层信息用动态偏移，自动推导的布局做不到，这里手写。
fn dynamic_pipeline(
    device: &Device,
    module: &ShaderModule,
    depth: Option<bool>,
) -> ComputePipeline {
    let buffer = |binding, ty, has_dynamic_offset| BindGroupLayoutEntry {
        binding,
        visibility: ShaderStages::COMPUTE,
        ty: BindingType::Buffer {
            ty,
            has_dynamic_offset,
            min_binding_size: None,
        },
        count: None,
    };
    let mut entries = vec![
        buffer(0, BufferBindingType::Uniform, true),
        buffer(1, BufferBindingType::Storage { read_only: false }, false),
    ];
    if let Some(multisampled) = depth {
        entries.push(BindGroupLayoutEntry {
            binding: 2,
            visibility: ShaderStages::COMPUTE,
            ty: BindingType::Texture {
                sample_type: TextureSampleType::Depth,
                view_dimension: TextureViewDimension::D2,
                multisampled,
            },
            count: None,
        });
    }
    let layout = device.create_bind_group_layout(&BindGroupLayoutDescriptor {
        label: Some("occlusion pyramid"),
        entries: &entries,
    });
    let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
        label: Some("occlusion pyramid"),
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    device.create_compute_pipeline(&ComputePipelineDescriptor {
        label: Some("occlusion pyramid"),
        layout: Some(&layout),
        module,
        entry_point: Some(if depth.is_some() { "reduce" } else { "down" }),
        compilation_options: Default::default(),
        cache: None,
    })
}

#[cfg(test)]
mod shader_tests {
    use mw_graphics::shader_check::{unlisted, validate};
    use std::path::Path;

    #[test]
    fn every_shader_is_valid() {
        let sources: Vec<String> = super::fixed_sources()
            .into_iter()
            .chain([false, true].map(super::pyramid_source))
            .collect();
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
