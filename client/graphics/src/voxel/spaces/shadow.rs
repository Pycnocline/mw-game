//! 会动的格子投下的影子。
//!
//! 静止世界的阴影图照旧缓存，很少重画。有会动的格子时另备一张：先把静止的那张整张复制过来，
//! 再只画会动的区块，着色器读这一张。所以巨构转起来，每次重画的只有它自己。
use super::{Space, Spaces};
use crate::voxel::shadow::{self, Shadow};
use crate::voxel::shadow_cache::ShadowCache;
use crate::voxel::shadow_layer::REACH;
use crate::voxel::VoxelRenderer;
use mw_scene::voxel::{Placement, SpaceId};
use wgpu::*;

/// 有没画进去的小挪动时，最多欠这么多帧。
const SETTLE: u32 = 30;

/// 会动的影子多久重画一次。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShadowPace {
    /// 近处、远处两张阴影图至少隔几帧重画，1 是每帧。
    pub every: [u32; 2],
    /// 移动不到这么多个阴影纹素时不重画，影子的边挪不了一格，看不出来。
    pub texels: f64,
}

impl Default for ShadowPace {
    /// 暂定值，等真机的耗时出来再定。
    fn default() -> Self {
        Self {
            every: [1, 1],
            texels: 0.5,
        }
    }
}

/// 一个投下影子的格子画进阴影图时的样子。
type Drawn = (SpaceId, u64, Placement);

/// 一张阴影图里会动的部分。
#[derive(Default)]
struct Layer {
    /// 上次画进去的，还没画过时是 `None`。
    drawn: Option<Vec<Drawn>>,
    /// 距上次重画多少帧。
    age: u32,
    /// 这一帧要不要重画。
    due: bool,
}

#[derive(Default)]
pub(in crate::voxel) struct MovingShadows {
    pub pace: ShadowPace,
    layers: [Layer; 2],
    redraws: u64,
}

impl Layer {
    /// 与上次画的相比，是否有格子增减、换了方块，或挪动超过 `slack` 格。
    fn stale(&self, now: &[Drawn], spaces: &Spaces, slack: f64) -> bool {
        let Some(drawn) = &self.drawn else {
            return true;
        };
        drawn.len() != now.len()
            || drawn.iter().zip(now).any(|(old, new)| {
                let moved = || {
                    let bounds = spaces.all.get(&new.0).and_then(Space::bounds);
                    bounds.map_or(0., |b| old.2.travel(&new.2, &b))
                };
                (old.0, old.1) != (new.0, new.1) || moved() > slack
            })
    }
}

impl MovingShadows {
    /// 格子被去掉：同一个编号以后可能是另一批方块，不能再拿来比较。
    pub fn forget(&mut self) {
        self.layers.iter_mut().for_each(|l| l.drawn = None);
    }
}

impl Spaces {
    /// 决定这一帧哪张阴影图要重画会动的部分，并选好投射体。
    /// `layers` 依次是静止那张的缓存、这一帧是否重画、最多画多少个区块。
    pub fn select_shadows(
        &mut self,
        gpu: (&Device, &Queue),
        layers: [(&ShadowCache, bool, usize); 2],
        radii: [f32; 2],
        maps: Option<&Shadow>,
    ) {
        let Some(maps) = maps.filter(|s| s.mixed.is_some()) else {
            return;
        };
        let sizes = [maps.size, shadow::FAR.0];
        for (i, (cache, redrawn, limit)) in layers.into_iter().enumerate() {
            if i > 0 && !maps.has_far {
                break;
            }
            let (radius, centre) = (radii[i], cache.anchor());
            let near = |s: &Space| s.distance(centre).is_some_and(|d| d <= radius + REACH);
            let now: Vec<Drawn> = self
                .all
                .iter()
                .filter(|(_, s)| near(s))
                .filter_map(|(id, s)| Some((*id, s.table.version(), s.place?)))
                .collect();
            let slack = self.shadows.pace.texels * f64::from(2. * radius) / f64::from(sizes[i]);
            let layer = &self.shadows.layers[i];
            // 新换上的图是空的，会把一切都算成在影子里，不能等。
            let rested = layer.drawn.is_none() || layer.age + 1 >= self.shadows.pace.every[i];
            // 挪得太少而没画的，过一阵也补上，停下以后影子不会一直差一点。
            let settled = layer.age >= SETTLE && layer.drawn.as_ref() != Some(&now);
            let due = redrawn || settled || rested && layer.stale(&now, self, slack);
            let layer = &mut self.shadows.layers[i];
            layer.age = layer.age.saturating_add(1);
            layer.due = due;
            if !due {
                continue;
            }
            layer.age = 0;
            self.shadows.redraws += 1;
            for (id, _, place) in &now {
                if let Some(space) = self.all.get_mut(id) {
                    let at = (place.point_in(centre), radius);
                    let sun = place.way_in(cache.sun());
                    space.casters[i].select(&space.table, gpu, at, sun, limit);
                }
            }
            layer.drawn = Some(now);
        }
    }
}

impl VoxelRenderer {
    /// 会动的影子多久重画一次。
    pub fn set_shadow_pace(&mut self, pace: ShadowPace) {
        self.spaces.shadows.pace = pace;
    }

    /// 会动的影子累计重画过多少次，两张阴影图合计。
    pub fn moving_shadow_redraws(&self) -> u64 {
        self.spaces.shadows.redraws
    }

    /// 有会动的格子时换上混合的阴影图，没有了就换回来。
    pub(in crate::voxel) fn fit_mixed_shadows(&mut self, device: &Device) {
        let on = !self.spaces.all.is_empty();
        // 夜里不会走到选投射体那一步；不清掉的话会一直照白天最后一次的计划画。
        self.spaces
            .shadows
            .layers
            .iter_mut()
            .for_each(|l| l.due = false);
        if let Some(shadow) = &mut self.shadow {
            if shadow.mix(device, on) {
                self.layouts.bind_shadow(device, shadow);
                self.spaces.shadows.layers = Default::default();
            }
        }
    }

    /// 重画第 `i` 张混合阴影图。静止的那张已经是最新的。
    pub(in crate::voxel) fn draw_moving_shadows(
        &self,
        encoder: &mut CommandEncoder,
        shadow: &Shadow,
        i: usize,
        pipelines: [Option<&RenderPipeline>; 2],
    ) {
        let layer = &self.spaces.shadows.layers[i];
        let Some(mixed) = shadow.mixed.as_ref().filter(|_| layer.due) else {
            return;
        };
        let still = [&shadow.view, &shadow.far_view][i].texture();
        let target = &mixed[i];
        encoder.copy_texture_to_texture(
            still.as_image_copy(),
            target.texture().as_image_copy(),
            still.size(),
        );
        let drawn = layer.drawn.as_deref().unwrap_or_default();
        if drawn.is_empty() {
            return;
        }
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            label: Some("moving shadow"),
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: target,
                depth_ops: Some(Operations {
                    load: LoadOp::Load,
                    store: StoreOp::Store,
                }),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.set_bind_group(1, &self.groups[1], &[]);
        if let Some(group) = self.surfaces.group().filter(|_| self.caps().deferred) {
            pass.set_bind_group(1, group, &[]);
        }
        for pipeline in pipelines.iter().copied().flatten() {
            pass.set_pipeline(pipeline);
            for space in drawn.iter().filter_map(|d| self.spaces.all.get(&d.0)) {
                pass.set_bind_group(2, &space.group, &[]);
                space.casters[i].record(&mut pass, &self.arena);
            }
        }
        if let Some(frames) = self
            .pipelines
            .frame_shadow
            .as_ref()
            .filter(|_| pipelines[1].is_some())
        {
            pass.set_pipeline(frames);
            for space in drawn.iter().filter_map(|d| self.spaces.all.get(&d.0)) {
                pass.set_bind_group(2, &space.group, &[]);
                space.casters[i].record_frames(&mut pass, &self.translucent_arena);
            }
        }
    }
}
