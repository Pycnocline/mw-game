//! 远景的渲染管线和着色器全局量。

use bytemuck::{Pod, Zeroable};
use mw_graphics::DEPTH;
use wgpu::*;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(crate) struct Uniforms {
    pub(crate) inv_eye_proj: [[f32; 4]; 4],
    pub(crate) eye: [f32; 4],
    pub(crate) sun: [f32; 4],
    pub(crate) field: [f32; 4],
    pub(crate) fog: [f32; 4],
    pub(crate) eye_proj: [[f32; 4]; 4],
    /// xyz 朝上的天光，w 是画面宽。
    pub(crate) sky_up: [f32; 4],
    /// xyz 朝四周的天光，w 是画面高。
    pub(crate) sky_side: [f32; 4],
    pub(crate) main_light: [f32; 4],
    pub(crate) detail: [f32; 4],
}

pub(crate) struct Pipeline {
    pub(crate) pipeline: RenderPipeline,
    /// 最高档的那条：写深度，不读深度贴图。
    pub(crate) top: bool,
    pub(crate) samples: u32,
    pub(crate) format: TextureFormat,
}

/// 拼好的着色器源码。多重采样时深度贴图类型不同。
pub fn source(samples: u32) -> String {
    let kind = if samples > 1 {
        "texture_depth_multisampled_2d"
    } else {
        "texture_depth_2d"
    };
    format!(
        "@group(0) @binding(1) var depth: {kind};\n\
         fn depth_at(p: vec2<i32>) -> f32 {{ return textureLoad(depth, p, 0); }}\n\
         fn depth_size() -> vec2<u32> {{ return textureDimensions(depth); }}\n{}\n{}",
        mw_graphics::effect::WATER_BODY,
        include_str!("shader.wgsl")
    )
}

impl Pipeline {
    pub(crate) fn new(device: &Device, samples: u32, format: TextureFormat, top: bool) -> Self {
        let module = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("horizon"),
            source: ShaderSource::Wgsl(source(samples).into()),
        });
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("horizon"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some(if top { "far_top" } else { "far" }),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: (!top).then_some(BlendState::ALPHA_BLENDING),
                    // 最高档的 a 用来标出海面。
                    write_mask: if top {
                        ColorWrites::ALL
                    } else {
                        ColorWrites::COLOR
                    },
                })],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: top.then(|| DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(true),
                depth_compare: Some(CompareFunction::LessEqual),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: MultisampleState {
                count: if top { samples } else { 1 },
                ..Default::default()
            },
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            top,
            samples,
            format,
        }
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn water_tones_match_the_near_water() {
        let tones = |source: &str| {
            let from = source.find("const WATER_TONE").expect("有水色表");
            let end = source[from..].find(';').expect("以分号结尾");
            source[from..from + end].to_string()
        };
        let near = tones(mw_graphics::voxel::pack::BUILTIN_TOP);
        assert_eq!(tones(include_str!("shader.wgsl")), near);
    }
}

#[cfg(test)]
mod shader_tests {
    use mw_graphics::shader_check::{unlisted, validate};
    use std::path::Path;

    #[test]
    fn every_shader_is_valid() {
        let sources: Vec<String> = [1, 4].map(super::source).into();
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
