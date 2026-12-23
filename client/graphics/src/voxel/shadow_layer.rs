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
/// 区块中心在覆盖半径外多远以内也算进来：区块对角线的一半。
pub(super) const REACH: f32 = 14.;

/// 投射阴影的区块由近到远，与它们的批计划；和主画面共用原点缓冲。
pub(super) struct Casters {
    order: NearFar,
    plan: BatchPlan,
    /// 有玻璃的区块，只画边框的影子。
    frames: BatchPlan,
    scratch: select::Scratch,
    args: Option<GrowBuffer>,
}

impl Casters {
    /// `args`：设备支持间接绘制时的参数缓冲。
    pub fn new(args: Option<GrowBuffer>) -> Self {
        Self {
            order: NearFar::default(),
            plan: BatchPlan::default(),
            frames: BatchPlan::default(),
            scratch: select::Scratch::default(),
            args,
        }
    }

    /// 选出 `eye` 周围 `radius` 内可能投下影子的区块，最多 `limit` 个，按网格页合批，
    /// 写好间接参数。位置和太阳方向都用区块表自己的坐标。
    pub fn select(
        &mut self,
        table: &ChunkTable,
        (device, queue): (&Device, &Queue),
        (eye, radius): (Vec3, f32),
        sun: Vec3,
        limit: usize,
    ) {
        let reach = (radius + REACH) * (radius + REACH);
        let near = (0..table.len() as u32).filter(|&slot| {
            let chunk = table.chunk(slot);
            (chunk.opaque.is_some() || chunk.sheets.clear)
                && select::distance_sq(table, slot, eye) <= reach
        });
        self.order.sort(table, eye, near);
        self.order.truncate(limit);
        select::plan_opaque(
            table,
            &self.order,
            Facing::Light(sun),
            &mut self.scratch,
            &mut self.plan,
        );
        select::plan_translucent(table, &self.order, &mut self.frames, |s| s.clear);
        if let Some(args) = &mut self.args {
            args.write_bytes(device, queue, bytemuck::cast_slice(&self.plan.cmds));
        }
    }

    /// 管线和绑定组已经设好。
    pub fn record(&self, pass: &mut RenderPass<'_>, arena: &super::Arena) {
        let args = self.args.as_ref().map(|args| args.buffer());
        super::batch::record_plan(pass, arena, &self.plan, args);
    }

    /// 范围里有没有玻璃或冰。
    pub fn has_frames(&self) -> bool {
        !self.frames.cmds.is_empty()
    }

    /// 同上，画半透明方块里实心的部分。
    pub fn record_frames(&self, pass: &mut RenderPass<'_>, arena: &super::Arena) {
        super::batch::record_plan(pass, arena, &self.frames, None);
    }
}

pub(super) struct ShadowLayer {
    pub cache: ShadowCache,
    /// 这一帧要不要重画。
    pub dirty: bool,
    pub casters: Casters,
    limit: usize,
}

impl ShadowLayer {
    /// 近处、远处两层。`mdi`：设备支持间接绘制。
    pub fn pair(device: &Device, mdi: bool) -> [Self; 2] {
        let layer = |label, limit: usize, cache| Self {
            cache,
            dirty: false,
            casters: Casters::new(mdi.then(|| super::indirect_buffer(device, label, 1024))),
            limit,
        };
        [
            layer("shadow indirect", MAX_NEAR, ShadowCache::near()),
            layer("far shadow indirect", MAX_FAR, ShadowCache::far()),
        ]
    }
}

impl VoxelRenderer {
    fn casting_parts(&self) -> bool {
        self.pipelines.part_shadow.is_some() && self.parts.casts()
    }

    fn casting_models(&self) -> bool {
        self.pipelines.shadow.is_some() && (self.dynamic.has_draw() || self.unseen.has_draw())
    }

    /// 这一帧有没有会动的东西要投影子：机器部件、生物、掉落物和玩家。
    pub(super) fn casting_movers(&self) -> bool {
        self.shadow_on && (self.casting_parts() || self.casting_models())
    }

    /// 第一次有东西要投会动的影子时，把静止的影子分到单独一张图里，并让它重画。
    pub(super) fn ready_overlay(&mut self, device: &Device) {
        let wanted = self.casting_movers();
        let shadow = self.shadow.as_mut().filter(|_| wanted);
        if shadow.is_some_and(|s| s.split(device)) {
            self.casters[0].cache.reset();
        }
    }

    /// 近处阴影图 = 静止的影子 + 会动的部件和模型的影子。都没变时沿用上一帧的。
    fn overlay_parts(&self, encoder: &mut CommandEncoder, timer: Option<&GpuTimer>) {
        let Some((shadow, still)) = self
            .shadow
            .as_ref()
            .and_then(|s| Some((s, s.still.as_ref()?)))
        else {
            return;
        };
        let casting = self.casting_movers();
        if !(casting || self.parts.cast_before || self.casters[0].dirty) {
            return;
        }
        let (from, to) = (still.texture(), shadow.view.texture());
        encoder.copy_texture_to_texture(from.as_image_copy(), to.as_image_copy(), to.size());
        if casting {
            let mut pass = self.shadow_pass(encoder, &shadow.view, LoadOp::Load, timer);
            if let Some(pipeline) = self.pipelines.part_shadow.as_ref() {
                pass.set_pipeline(pipeline);
                self.draw_part_shadows(&mut pass);
            }
            if let Some(pipeline) = self.pipelines.shadow.as_ref() {
                pass.set_pipeline(pipeline);
                pass.set_bind_group(2, &self.dynamic_origin_group, &[]);
                self.dynamic.draw(&mut pass);
                self.unseen.draw(&mut pass);
            }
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
        if let Some(group) = self.surfaces.group().filter(|_| self.caps().deferred) {
            pass.set_bind_group(1, group, &[]);
        }
        if let Some(t) = timer {
            t.open(&mut pass);
        }
        pass
    }

    /// Origins are shared with the main pass and already written by `prepare`.
    pub(super) fn select_shadow_casters(&mut self, device: &Device, queue: &Queue, eye: Vec3) {
        let near = self.shadow.as_ref().map_or(shadow::RADIUS, |s| s.radius);
        let radii = [near, shadow::FAR.1];
        for (layer, radius) in self.casters.iter_mut().zip(radii) {
            if layer.dirty {
                let (sun, limit) = (layer.cache.sun(), layer.limit);
                let gpu = (device, queue);
                layer
                    .casters
                    .select(&self.chunks, gpu, (eye, radius), sun, limit);
            }
        }
        self.ready_stained(device);
        if self.shadow_on {
            // 会动的影子画在近处那张上，变了就要重新复制。
            let parts = self.casting_movers() || self.parts.cast_before;
            let [near, far] = &self.casters;
            let layers = [
                (&near.cache, near.dirty || parts, near.limit),
                (&far.cache, far.dirty, far.limit),
            ];
            self.spaces
                .select_shadows((device, queue), layers, radii, self.shadow.as_ref());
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
        for (i, (layer, target)) in self.casters.iter().zip(targets).enumerate() {
            let (name, view, pipeline, plants) = target;
            if let Some(pipeline) = pipeline.as_ref().filter(|_| layer.dirty) {
                self.draw_layer(encoder, layer, view, [Some(pipeline), plants], timer);
            }
            if i == 0 {
                self.draw_stained(encoder, shadow);
                self.overlay_parts(encoder, timer);
            }
            if let Some(pipeline) = pipeline {
                self.draw_moving_shadows(encoder, shadow, i, [Some(pipeline), plants]);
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
        for pipeline in pipelines.iter().copied().flatten() {
            pass.set_pipeline(pipeline);
            layer.casters.record(&mut pass, &self.arena);
        }
        // 镂空的影子只有近处那张有。
        if let Some(frames) = self
            .pipelines
            .frame_shadow
            .as_ref()
            .filter(|_| pipelines[1].is_some())
        {
            pass.set_pipeline(frames);
            layer
                .casters
                .record_frames(&mut pass, &self.translucent_arena);
        }
        if let Some(t) = timer {
            t.close(&mut pass);
        }
    }
}
