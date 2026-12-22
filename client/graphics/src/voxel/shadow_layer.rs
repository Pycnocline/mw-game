//! 一张阴影图的投射体：什么时候重画、画哪些区块。近处和远处各一份，互不影响。
use super::batch::BatchPlan;
use super::chunk_table::ChunkTable;
use super::facing::Facing;
use super::gpu_buf::GrowBuffer;
use super::select::{self, NearFar};
use super::shadow_cache::ShadowCache;
use super::{shadow, VoxelRenderer};
use crate::gpu_timer::GpuTimer;
use glam::Vec3;
use wgpu::*;

/// 近处阴影图最多画多少个区块，超出时留最近的。
const MAX_NEAR: usize = 1024;
/// 远处覆盖的面积大得多。
const MAX_FAR: usize = 6144;

pub(super) struct ShadowLayer {
    pub cache: ShadowCache,
    /// 这一帧要不要重画。
    pub dirty: bool,
    /// 投射阴影的区块由近到远，与它们的批计划；和主画面共用原点缓冲。
    order: NearFar,
    plan: BatchPlan,
    scratch: select::Scratch,
    args: Option<GrowBuffer>,
    limit: usize,
}

impl ShadowLayer {
    /// 近处、远处两层。`mdi`：设备支持间接绘制。
    pub fn pair(device: &Device, mdi: bool) -> [Self; 2] {
        let layer = |label, limit: usize, cache| Self {
            cache,
            dirty: false,
            order: NearFar::default(),
            plan: BatchPlan::default(),
            scratch: select::Scratch::default(),
            args: mdi.then(|| super::indirect_buffer(device, label, 1024)),
            limit,
        };
        [
            layer("shadow indirect", MAX_NEAR, ShadowCache::near()),
            layer("far shadow indirect", MAX_FAR, ShadowCache::far()),
        ]
    }

    /// 选出 `radius` 内可能投下影子的区块，按网格页合批，写好间接参数。
    fn select(
        &mut self,
        table: &ChunkTable,
        device: &Device,
        queue: &Queue,
        eye: Vec3,
        radius: f32,
    ) {
        if !self.dirty {
            return;
        }
        let reach = (radius + 14.) * (radius + 14.);
        let near = (0..table.len() as u32).filter(|&slot| {
            table.chunk(slot).opaque.is_some() && select::distance_sq(table, slot, eye) <= reach
        });
        self.order.sort(table, eye, near);
        self.order.truncate(self.limit);
        let facing = Facing::Light(self.cache.sun());
        select::plan_opaque(
            table,
            &self.order,
            facing,
            &mut self.scratch,
            &mut self.plan,
        );
        if let Some(args) = &mut self.args {
            args.write_bytes(device, queue, bytemuck::cast_slice(&self.plan.cmds));
        }
    }
}

impl VoxelRenderer {
    /// 这一帧有没有会动的部件要投影子。
    pub(super) fn casting_parts(&self) -> bool {
        self.shadow_on && self.pipelines.part_shadow.is_some() && self.parts.casts()
    }

    /// 第一次有部件投影子时，把静止的影子分到单独一张图里，并让它重画。
    pub(super) fn ready_overlay(&mut self, device: &Device) {
        let wanted = self.casting_parts();
        let shadow = self.shadow.as_mut().filter(|_| wanted);
        if shadow.is_some_and(|s| s.split(device)) {
            self.casters[0].cache.reset();
        }
    }

    /// 近处阴影图 = 静止的影子 + 会动部件的影子。都没变时沿用上一帧的。
    fn overlay_parts(&self, encoder: &mut CommandEncoder, timer: Option<&GpuTimer>) {
        let Some((shadow, still)) = self
            .shadow
            .as_ref()
            .and_then(|s| Some((s, s.still.as_ref()?)))
        else {
            return;
        };
        let casting = self.casting_parts();
        if !(casting || self.parts.cast_before || self.casters[0].dirty) {
            return;
        }
        let (from, to) = (still.texture(), shadow.view.texture());
        encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), to.size());
        if let Some(pipeline) = self.pipelines.part_shadow.as_ref().filter(|_| casting) {
            let mut pass = self.shadow_pass(encoder, &shadow.view, LoadOp::Load, timer);
            pass.set_pipeline(pipeline);
            self.draw_part_shadows(&mut pass);
            if let Some(t) = timer {
                t.close(&mut pass);
            }
        }
    }

    /// 只写深度的通道，绑好各组。
    fn shadow_pass<'e>(
        &self,
        encoder: &'e mut CommandEncoder,
        view: &TextureView,
        load: LoadOp<f32>,
        timer: Option<&GpuTimer>,
    ) -> RenderPass<'e> {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("voxel shadow"),
            color_attachments: &[],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(Operations {
                    load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        for (i, group) in self.groups.iter().enumerate() {
            pass.set_bind_group(i as u32, group, &[]);
        }
        if let Some(t) = timer {
            t.open(&mut pass);
        }
        pass
    }

    /// Origins are shared with the main pass and already written by `prepare`.
    pub(super) fn select_shadow_casters(&mut self, device: &Device, queue: &Queue, eye: Vec3) {
        let near = self.shadow.as_ref().map_or(shadow::RADIUS, |s| s.radius);
        for (layer, radius) in self.casters.iter_mut().zip([near, shadow::FAR.1]) {
            layer.select(&self.chunks, device, queue, eye, radius);
        }
    }

    /// Renders the sun shadow maps that are dirty, batched by arena page. Call before
    /// the main pass; does nothing when both are clean, on the baseline tier, or with the sun too low.
    /// `timer` gets a mark for each map.
    pub(crate) fn draw_shadow(&self, encoder: &mut CommandEncoder, timer: Option<&GpuTimer>) {
        let Some(shadow) = &self.shadow else {
            return;
        };
        let targets = [
            (
                "shadow",
                shadow.still.as_ref().unwrap_or(&shadow.view),
                &self.pipelines.shadow,
                self.pipelines.plant_shadow.as_ref(),
            ),
            (
                "shadow_far",
                &shadow.far_view,
                &self.pipelines.far_shadow,
                None,
            ),
        ];
        for (layer, (name, view, pipeline, plants)) in self.casters.iter().zip(targets) {
            if let Some(pipeline) = pipeline.as_ref().filter(|_| layer.dirty) {
                self.draw_layer(encoder, layer, view, [Some(pipeline), plants], timer);
            }
            if name == "shadow" {
                self.overlay_parts(encoder, timer);
            }
            // 没重画也打点：报告里这一步是 0，而不是缺一行。
            if let Some(t) = timer {
                t.mark(encoder, name);
            }
        }
    }

    fn draw_layer(
        &self,
        encoder: &mut CommandEncoder,
        layer: &ShadowLayer,
        view: &TextureView,
        pipelines: [Option<&RenderPipeline>; 2],
        timer: Option<&GpuTimer>,
    ) {
        let mut pass = self.shadow_pass(encoder, view, LoadOp::Clear(1.), timer);
        for pipeline in pipelines.into_iter().flatten() {
            pass.set_pipeline(pipeline);
            super::batch::record_plan(
                &mut pass,
                &self.arena,
                &layer.plan,
                layer.args.as_ref().map(|args| args.buffer()),
            );
        }
        if let Some(t) = timer {
            t.close(&mut pass);
        }
    }
}
