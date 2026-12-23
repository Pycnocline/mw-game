//! 一张平面倒影的资源和画法：翻过去的相机先写几何贴图，再打光。选高度和摆相机在 `planar.rs`。
use super::planar::Seen;
use super::turned::{cut_at, kept};
use crate::view::{Lens, Rays};
use crate::voxel::deferred::Geometry;
use crate::voxel::gpu_buf::GrowBuffer;
use crate::voxel::select::{Change, Selection};
use crate::voxel::shadow::Shadow;
use crate::voxel::{batch, indirect_buffer, Globals, VoxelRenderer};
use glam::{Mat4, Vec2, Vec3};
use wgpu::*;

/// 画一张倒影用的相机。
#[derive(Clone, Copy, Default)]
pub(crate) struct PlanarCamera {
    /// 以 `eye` 为原点。
    pub eye_proj: Mat4,
    pub eye: Vec3,
    /// 水面高度：视点在它下面时只画高于它的部分，在它上面时只画低于它的部分。
    pub cut: f32,
    pub size: [u32; 2],
}

/// 照着一个高度画的倒影。
pub(super) struct Looking {
    globals: Buffer,
    lens: Buffer,
    group: BindGroup,
    selection: Selection,
    indirect: Option<GrowBuffer>,
    geometry: Geometry,
    camera: PlanarCamera,
    color: TextureView,
    depth: TextureView,
}

/// 着色器只读、每帧重写的小缓冲。
pub(super) fn uniform(device: &Device, label: &str, size: usize) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: Some(label),
        size: size as u64,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn target(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        depth_slice: None,
        view,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Clear(Color::TRANSPARENT),
            store: StoreOp::Store,
        },
    })
}

impl Looking {
    /// 画到 `color`、`depth` 上，两者都是单层的视图。
    pub fn new(v: &VoxelRenderer, device: &Device, color: TextureView, depth: TextureView) -> Self {
        let size = [color.texture().width(), color.texture().height()];
        let globals = uniform(device, "planar globals", std::mem::size_of::<Globals>());
        let lens = uniform(device, "planar lens", std::mem::size_of::<Rays>());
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
        entries.extend(v.heavens.entries());
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: Some("planar globals"),
            layout: &v.layouts.globals,
            entries: &entries,
        });
        Self {
            globals,
            lens,
            group,
            selection: Selection::default(),
            indirect: (v.indirect.is_some())
                .then(|| indirect_buffer(device, "planar indirect", 1024)),
            geometry: Geometry::new(device, &v.layouts, size, depth.clone()),
            camera: PlanarCamera::default(),
            color,
            depth,
        }
    }

    pub fn camera(&self) -> PlanarCamera {
        self.camera
    }

    fn size(&self) -> [u32; 2] {
        let texture = self.color.texture();
        [texture.width(), texture.height()]
    }

    /// 摆好相机，选出要画的区块。返回水面着色要用的镜头。
    pub fn aim(&mut self, v: &VoxelRenderer, device: &Device, lens: &Lens, height: f32) -> Seen {
        let view_proj = lens.view_proj();
        let eye_proj = lens.eye_proj();
        let rays = lens.rays(Vec2::ZERO);
        let globals = Globals {
            view_proj: view_proj.to_cols_array(),
            inv_view_proj: view_proj.inverse().to_cols_array(),
            eye_time: lens.eye.extend(v.globals_now.eye_time[3]).to_array(),
            eye_proj: eye_proj.to_cols_array(),
            inv_eye_proj: eye_proj.inverse().to_cols_array(),
            ..v.globals_now
        };
        // 切掉水下部分要用的三个数放在镜头参数空着的位置。
        // 云影图照着真的视点画，第四个数是翻回去要抬高多少。
        let mut cut = rays;
        let size = self.size();
        let edge = cut_at(lens.eye, height);
        cut.corner[3] = edge;
        cut.planes[2] = 2. * (height - lens.eye.y);
        cut.right[3] = 1. / size[0] as f32;
        cut.down[3] = 1. / size[1] as f32;
        let write = |buffer, bytes| v.queue.write_buffer(buffer, 0, bytes);
        write(&self.globals, bytemuck::bytes_of(&globals));
        write(&self.lens, bytemuck::bytes_of(&cut));
        self.camera = PlanarCamera {
            eye_proj,
            eye: lens.eye,
            cut: edge,
            size,
        };
        let area = kept(view_proj, lens.eye, height);
        let change = self.selection.update(&v.chunks, area, lens.eye, |_| {});
        if let Some(args) = self.indirect.as_mut().filter(|_| change == Change::Rebuilt) {
            let cmds = bytemuck::cast_slice(&self.selection.opaque.cmds);
            args.write_bytes(device, &v.queue, cmds);
        }
        Seen::new(eye_proj, rays, lens.eye, height)
    }

    /// `solid`、`parts` 和 `frames`（玻璃边框）写几何，`light` 打光，`cubes` 最后把不走几何贴图的物体画上去。
    pub fn paint(
        &self,
        v: &VoxelRenderer,
        encoder: &mut CommandEncoder,
        [solid, parts, frames, light]: [&RenderPipeline; 4],
        shadow: &Shadow,
        cubes: Option<&dyn Fn(&mut RenderPass<'_>)>,
    ) {
        let depth = |ops| {
            Some(RenderPassDepthStencilAttachment {
                view: &self.depth,
                depth_ops: ops,
                stencil_ops: None,
            })
        };
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("planar solid"),
            color_attachments: &self.geometry.layers.each_ref().map(target),
            depth_stencil_attachment: depth(Some(Operations {
                load: LoadOp::Clear(1.),
                store: StoreOp::Store,
            })),
            ..Default::default()
        });
        v.bind_solid(&mut pass, solid);
        pass.set_bind_group(0, &self.group, &[]);
        let args = self.indirect.as_ref().map(|b| b.buffer());
        batch::record_plan(&mut pass, &v.arena, &self.selection.opaque, args);
        // 会动的格子和部件只画主画面里看得见的那些。
        v.record_spaces(&mut pass);
        if v.dynamic.has_draw() {
            pass.set_bind_group(2, &v.dynamic_origin_group, &[]);
            v.dynamic.draw(&mut pass);
        }
        if v.unseen.has_draw() {
            pass.set_bind_group(2, &v.dynamic_origin_group, &[]);
            v.unseen.draw(&mut pass);
        }
        v.bind_solid(&mut pass, parts);
        pass.set_bind_group(0, &self.group, &[]);
        v.draw_posed(&mut pass);
        if (self.selection.sheets(&v.chunks).or(v.spaces.sheets())).clear {
            v.bind_solid(&mut pass, frames);
            pass.set_bind_group(0, &self.group, &[]);
            v.record_frames(&mut pass, &self.selection.frames);
        }
        drop(pass);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("planar light"),
            color_attachments: &[target(&self.color)],
            depth_stencil_attachment: depth(None),
            ..Default::default()
        });
        pass.set_pipeline(light);
        pass.set_bind_group(0, &self.group, &[]);
        pass.set_bind_group(1, &self.geometry.group, &[]);
        if let Some(lamps) = &shadow.lamps {
            pass.set_bind_group(2, &lamps.group, &[]);
        }
        pass.set_bind_group(3, &shadow.group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        let Some(cubes) = cubes else { return };
        let kept = Operations {
            load: LoadOp::Load,
            store: StoreOp::Store,
        };
        cubes(&mut encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("planar cubes"),
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: &self.color,
                resolve_target: None,
                ops: kept,
            })],
            depth_stencil_attachment: depth(Some(Operations {
                load: LoadOp::Load,
                store: StoreOp::Store,
            })),
            ..Default::default()
        }));
    }
}
