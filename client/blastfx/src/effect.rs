//! 接进渲染器：推演、画进几何贴图，再给四周的地面补上火光和烟影。
use crate::draw::Draw;
use crate::show::{Shared, Show, Spark, BURSTS, FUSES, SPARKS};
use crate::sim::Sim;
use crate::volumes::{Parts, Volumes};
use bytemuck::{Pod, Zeroable};
use glam::{I64Vec3, Vec3};
use mw_graphics::effect::{FrameInputs, GeometryInputs, SceneEffect, SceneInputs};
use wgpu::*;

/// 太阳直射占白天地面受光的几成，烟影按它压暗。
const SUN_SHARE: f32 = 0.72;

/// 画面着色器的统一量，和 `scene.wgsl` 的 `Uniform` 一致。位置都减过渲染原点。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniform {
    eye_proj: [f32; 16],
    inverse: [f32; 16],
    eye: [f32; 4],
    sun: [f32; 4],
    origin: [f32; 4],
    counts: [f32; 4],
    bursts: [[f32; 4]; BURSTS],
    ages: [[f32; 4]; BURSTS],
    fuses: [[f32; 4]; FUSES],
    size: [f32; 4],
}

/// 爆炸通道，只有最高档会画。
pub struct BlastFx {
    shared: Shared,
    sim: Sim,
    draw: Draw,
    uniform: Buffer,
    sparks: Buffer,
    parts: Option<Parts>,
    /// 场和它的绑定组，第一次爆炸时建。
    field: Option<(Volumes, BindGroup)>,
    /// 这一帧画过，后面要给地面补光。
    kept: Option<BindGroup>,
}

impl BlastFx {
    /// 编好管线。场的显存等到第一次爆炸才占。
    pub fn new(device: &Device, shared: Shared) -> Self {
        let buffer = |label, size: usize, usage| {
            device.create_buffer(&BufferDescriptor {
                label: Some(label),
                size: size as u64,
                usage: usage | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        };
        Self {
            shared,
            sim: Sim::new(device),
            draw: Draw::new(device),
            uniform: buffer("blast frame", size_of::<Uniform>(), BufferUsages::UNIFORM),
            sparks: buffer(
                "blast sparks",
                SPARKS * size_of::<Spark>(),
                BufferUsages::VERTEX,
            ),
            parts: None,
            field: None,
            kept: None,
        }
    }

    fn upload(&self, queue: &Queue, show: &Show, frame: &FrameInputs) {
        // 整数先减，离世界原点再远也不丢精度。
        let [x, z] = frame.origin;
        let shift = (show.base.as_i64vec3() - I64Vec3::new(x, 0, z)).as_vec3();
        let near = |p: [f32; 4]| {
            let [x, y, z, w] = p;
            (Vec3::new(x, y, z) + shift).extend(w).to_array()
        };
        let mut u = Uniform::zeroed();
        u.eye_proj = frame.eye_proj.to_cols_array();
        u.inverse = frame.eye_proj.inverse().to_cols_array();
        u.eye = frame.eye.extend(show.time).to_array();
        u.sun = frame.sun.extend(SUN_SHARE * frame.daylight).to_array();
        u.origin = near(show.corner.extend(show.cell.max(0.01)).to_array());
        for (i, (at, age)) in show.bursts.iter().take(BURSTS).enumerate() {
            u.bursts[i] = near(*at);
            u.ages[i][0] = *age;
        }
        for (slot, f) in u.fuses.iter_mut().zip(&show.fuses) {
            *slot = near(*f);
        }
        let smoky = f32::from(u8::from(show.smoky));
        let [bursts, fuses] = [show.bursts.len().min(BURSTS), show.fuses.len().min(FUSES)];
        u.counts = [bursts as f32, fuses as f32, smoky, show.flash];
        u.size = [frame.size[0] as f32, frame.size[1] as f32, 0., 0.];
        queue.write_buffer(&self.uniform, 0, bytemuck::bytes_of(&u));
        let sparks: Vec<Spark> = show
            .sparks
            .iter()
            .take(SPARKS)
            .map(|k| Spark {
                at: (Vec3::from(k.at) + shift).to_array(),
                ..*k
            })
            .collect();
        queue.write_buffer(&self.sparks, 0, bytemuck::cast_slice(&sparks));
    }
}

fn onto(view: &TextureView) -> Option<RenderPassColorAttachment<'_>> {
    Some(RenderPassColorAttachment {
        depth_slice: None,
        view,
        resolve_target: None,
        ops: Operations {
            load: LoadOp::Load,
            store: StoreOp::Store,
        },
    })
}

impl SceneEffect for BlastFx {
    fn needs_grid(&self) -> bool {
        true
    }

    fn light(
        &mut self,
        device: &Device,
        queue: &Queue,
        encoder: &mut CommandEncoder,
        g: &GeometryInputs<'_>,
    ) {
        self.kept = None;
        let mut show = self.shared.take();
        if !show.any() {
            return;
        }
        let parts = self.parts.get_or_insert_with(|| Parts::new(device, queue));
        if self.field.is_none() || show.work.fresh {
            // 新建的贴图是全零，比清一遍旧的省事；换场很少发生。
            let volumes = Volumes::new(device);
            let bound = self.draw.bind_field(device, &self.uniform, &volumes, parts);
            self.field = Some((volumes, bound));
            self.sim.forget();
        }
        if let Some(step) = &mut show.work.step {
            // 太阳落得很低时斜着穿过的烟太长，按不低于这个角度算。
            let sun = g.frame.sun;
            let sun = sun.with_y(sun.y.max(0.2)).normalize_or(Vec3::Y);
            step.sun = sun.extend(0.).to_array();
        }
        self.upload(queue, &show, &g.frame);
        let (Some((volumes, field)), Some(parts)) = (&self.field, &self.parts) else {
            return;
        };
        if let Some(grid) = g.grid {
            let to = (device, queue);
            self.sim
                .record(to, encoder, (volumes, parts), grid, &show.work);
        }
        // 熏黑那遍正在写颜色层，颜色的位置先放形状。
        let reading = [g.depth, g.shape, g.shape, g.material];
        let reading = self.draw.bind_screen(device, reading);
        if !show.bursts.is_empty() || !show.fuses.is_empty() {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: Some("blast scorch"),
                color_attachments: &[onto(g.albedo), onto(g.light)],
                ..Default::default()
            });
            pass.set_pipeline(&self.draw.scorch);
            pass.set_bind_group(0, field, &[]);
            pass.set_bind_group(1, &reading, &[]);
            pass.draw(0..3, 0..1);
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("blast smoke"),
            color_attachments: &[
                onto(g.albedo),
                onto(g.shape),
                onto(g.light),
                onto(g.material),
            ],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: g.depth,
                depth_ops: Some(Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, field, &[]);
        if show.smoky {
            pass.set_pipeline(&self.draw.smoke);
            pass.draw(0..3, 0..1);
        }
        let many = show.sparks.len().min(SPARKS) as u32;
        if many > 0 {
            pass.set_pipeline(&self.draw.spark);
            pass.set_vertex_buffer(0, self.sparks.slice(..));
            pass.draw(0..36, 0..many);
        }
        drop(pass);
        if show.smoky {
            let views = [g.depth, g.albedo, g.shape, g.material];
            self.kept = Some(self.draw.bind_screen(device, views));
        }
    }

    fn record(
        &mut self,
        device: &Device,
        _: &Queue,
        encoder: &mut CommandEncoder,
        scene: &SceneInputs<'_>,
    ) {
        let (Some(kept), Some((_, field))) = (&self.kept, &self.field) else {
            return;
        };
        let ground = self.draw.ground(device, scene.format);
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("blast ground"),
            color_attachments: &[onto(scene.color)],
            ..Default::default()
        });
        pass.set_pipeline(ground);
        pass.set_bind_group(0, field, &[]);
        pass.set_bind_group(1, kept, &[]);
        pass.draw(0..3, 0..1);
    }
}
