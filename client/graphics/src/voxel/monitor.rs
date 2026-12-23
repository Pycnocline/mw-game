//! 监控画面：从探头的位置把已上传的世界再画一遍，画进一张小贴图。
//!
//! 固定用内置基础档画（贴图、造型和区块里烘好的光照与游戏一致，不带阴影和后处理），和当前
//! 光影档位无关。区块、生物和掉落物沿用主画面那一份，这里只有镜头不同的全局量和区块选择。
//! 会动的机器部件按主画面的视野裁过，主画面没看到的不在监控里。

use super::batch;
use super::pack::ShaderPack;
use super::pipeline_set::PipelineSet;
use super::select::Selection;
use super::{Globals, VoxelRenderer};
use crate::pipeline::{Output, DEPTH};
use crate::view::Lens;
use glam::Vec2;
use mw_scene::voxel::monitor::{Feed, ASPECT, FOVY};
use wgpu::*;

/// 画面贴图的尺寸。
pub(crate) const SIZE: [u32; 2] = [384, 216];
/// 画面贴图的格式：存显示空间的颜色。
pub(crate) const FORMAT: TextureFormat = TextureFormat::Rgba8Unorm;

/// 一路画面自己的资源。
pub(crate) struct FeedView {
    pub color: TextureView,
    depth: TextureView,
    globals: Buffer,
    lens: Buffer,
    group: BindGroup,
    selection: Selection,
}

impl VoxelRenderer {
    /// 监控用的管线，和换不换光影档位无关，建一次就行。
    pub(crate) fn monitor_pipelines(&self, device: &Device) -> Result<PipelineSet, String> {
        let output = Output {
            format: FORMAT,
            samples: 1,
        };
        self.layouts.build(device, &ShaderPack::builtin(), output)
    }

    pub(crate) fn monitor_view(&self, device: &Device) -> FeedView {
        let texture = |format, usage| {
            device
                .create_texture(&TextureDescriptor {
                    label: Some("monitor feed"),
                    size: Extent3d {
                        width: SIZE[0],
                        height: SIZE[1],
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: TextureDimension::D2,
                    format,
                    usage,
                    view_formats: &[],
                })
                .create_view(&Default::default())
        };
        let uniform = |size: usize| {
            device.create_buffer(&BufferDescriptor {
                label: Some("monitor view"),
                size: size as u64,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        let globals = uniform(std::mem::size_of::<Globals>());
        let lens = uniform(std::mem::size_of::<crate::view::Rays>());
        let mut entries = vec![
            BindGroupEntry {
                binding: 0,
                resource: globals.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: lens.as_entire_binding(),
            },
        ];
        entries.extend(self.heavens.entries());
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("monitor view"),
            layout: &self.layouts.globals,
            entries: &entries,
        });
        let both = TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING;
        FeedView {
            color: texture(FORMAT, both),
            depth: texture(DEPTH, TextureUsages::RENDER_ATTACHMENT),
            globals,
            lens,
            group,
            selection: Selection::default(),
        }
    }

    /// 画一路画面。要在这一帧的 `prepare` 之后调用。探头所在的区块还没上传时不画，返回 `false`。
    pub(crate) fn draw_monitor_view(
        &self,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        pipelines: &PipelineSet,
        into: &mut FeedView,
        feed: &Feed,
    ) -> bool {
        let [ox, oz] = self.origin.blocks();
        let [x, y, z] = feed.camera;
        let chunk =
            [i64::from(x) - ox, i64::from(y), i64::from(z) - oz].map(|v| v.div_euclid(16) as i32);
        if self.chunks.get(&chunk).is_none() {
            return false;
        }
        let (eye, forward, up) = feed.lens([ox, oz]);
        let far = f32::from(feed.range) + 2.;
        let lens = Lens {
            eye: eye.as_dvec3(),
            forward,
            up,
            fovy: FOVY,
            aspect: ASPECT,
            far,
            seconds: self.globals_now.eye_time[3],
        };
        let view_proj = lens.view_proj();
        let mut globals = self.globals_now;
        globals.view_proj = view_proj.to_cols_array();
        globals.inv_view_proj = view_proj.inverse().to_cols_array();
        globals.eye_time = eye.extend(lens.seconds).to_array();
        // 颜色按显示空间写；视距尽头融进天色。
        globals.range = [far * 0.75, far, 0., 0.];
        globals.shadow[0] = 0.;
        globals.far[0] = 0.;
        globals.held = [0.; 4];
        globals.eye_proj = lens.eye_proj().to_cols_array();
        globals.inv_eye_proj = lens.eye_proj().inverse().to_cols_array();
        globals.cabin_half = [0.; 4];
        queue.write_buffer(&into.globals, 0, bytemuck::bytes_of(&globals));
        queue.write_buffer(&into.lens, 0, bytemuck::bytes_of(&lens.rays(Vec2::ZERO)));
        into.selection.update(&self.chunks, view_proj, eye, |_| {});
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("monitor feed"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: &into.color,
                resolve_target: None,
                ops: Operations {
                    load: LoadOp::Clear(Color::BLACK),
                    store: StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &into.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Clear(1.),
                    store: StoreOp::Discard,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        let bind = |pass: &mut RenderPass<'_>, pipeline: &RenderPipeline| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, &into.group, &[]);
            pass.set_bind_group(1, &self.groups[1], &[]);
            pass.set_bind_group(2, &self.groups[2], &[]);
        };
        bind(&mut pass, &pipelines.opaque);
        batch::record_plan(&mut pass, &self.arena, &into.selection.opaque, None);
        if self.dynamic.has_draw() || self.unseen.has_draw() {
            pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
            self.dynamic.draw(&mut pass);
            self.unseen.draw(&mut pass);
        }
        if let Some(parts) = &pipelines.parts {
            bind(&mut pass, parts);
            self.draw_posed(&mut pass);
        }
        bind(&mut pass, &pipelines.sky);
        pass.draw(0..3, 0..1);
        bind(&mut pass, &pipelines.translucent);
        let plan = &into.selection.translucent;
        batch::record_plan(&mut pass, &self.translucent_arena, plan, None);
        true
    }
}
