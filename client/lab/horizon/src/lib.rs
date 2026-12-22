//! 实验：超远视距。把加载范围之外的地形存成高度场，在显卡上逐像素追踪。
//!
//! 逐级最大值跳过空处的做法出自公开论文《Maximum mipmaps for fast, accurate, and scalable
//! dynamic height field rendering》（I3D 2008），代码自写。只画近处地形没画到的像素，
//! 所以不改近处画面。只依赖渲染器公开的 [`mw_graphics::effect`]；地形数据由桌面端喂入。
#![warn(missing_docs)]

mod field;
mod textures;

pub use field::{Field, CELL, REACH, SIZE};

use bytemuck::{Pod, Zeroable};
use mw_graphics::effect::{SceneEffect, SceneInputs};
use std::cell::RefCell;
use std::rc::Rc;
use textures::Textures;
use wgpu::*;

/// 实验编号，和清单里的一致。
pub const ID: &str = "far-horizon";

/// 桌面端往里放东西：新算好的远景，以及开始追踪的距离和雾。
#[derive(Default)]
pub struct Inbox {
    /// 待上传的远景。
    pub field: Option<Field>,
    /// 近处地形覆盖到的水平距离（方块）。
    pub near: f32,
    /// 雾起和雾满的距离，和近处地形一致。
    pub fog: [f32; 2],
}

/// 与实现方共享的收件箱。
pub type Feed = Rc<RefCell<Inbox>>;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    inv_view_proj: [[f32; 4]; 4],
    eye: [f32; 4],
    sun: [f32; 4],
    field: [f32; 4],
    fog: [f32; 4],
}

struct Pipeline {
    pipeline: RenderPipeline,
    samples: u32,
    format: TextureFormat,
}

/// 远景通道。
pub struct Horizon {
    feed: Feed,
    textures: Textures,
    uniforms: Buffer,
    pipeline: Option<Pipeline>,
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
         fn depth_size() -> vec2<u32> {{ return textureDimensions(depth); }}\n{}",
        include_str!("shader.wgsl")
    )
}

impl Pipeline {
    fn new(device: &Device, samples: u32, format: TextureFormat) -> Self {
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
                entry_point: Some("far"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::COLOR,
                })],
            }),
            primitive: PrimitiveState::default(),
            depth_stencil: None,
            multisample: MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        Self {
            pipeline,
            samples,
            format,
        }
    }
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
        }
    }
}

impl SceneEffect for Horizon {
    fn record(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
    ) {
        let mut inbox = self.feed.borrow_mut();
        if let Some(field) = inbox.field.take() {
            self.textures.set(queue, &field);
        }
        let Some((origin, top)) = self.textures.loaded else {
            return;
        };
        if !self
            .pipeline
            .as_ref()
            .is_some_and(|p| p.samples == scene.samples && p.format == scene.format)
        {
            self.pipeline = Some(Pipeline::new(device, scene.samples, scene.format));
        }
        let Some(p) = &self.pipeline else {
            return;
        };
        let linear = scene.linear || scene.format.is_srgb();
        let uniforms = Uniforms {
            inv_view_proj: scene.view_proj.inverse().to_cols_array_2d(),
            eye: scene.eye.extend(inbox.near).to_array(),
            sun: scene.sun.extend(scene.daylight).to_array(),
            field: [origin[0] as f32, origin[1] as f32, CELL as f32, top],
            fog: [inbox.fog[0], inbox.fog[1], f32::from(u8::from(linear)), 0.],
        };
        queue.write_buffer(&self.uniforms, 0, bytemuck::bytes_of(&uniforms));
        let entry = |binding, resource| BindGroupEntry { binding, resource };
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("horizon"),
            layout: &p.pipeline.get_bind_group_layout(0),
            entries: &[
                entry(0, self.uniforms.as_entire_binding()),
                entry(1, BindingResource::TextureView(scene.depth)),
                entry(2, BindingResource::TextureView(&self.textures.height_view)),
                entry(3, BindingResource::TextureView(&self.textures.color_view)),
            ],
        });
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
