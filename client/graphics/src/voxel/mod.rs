//! Chunk-mesh drawing: upload by revision, frustum culling, sky and fog.
//! The caller owns the render pass; this type only records draws into it.
mod arena;
mod chunk_store;
pub mod compose;
pub mod pack;
pub mod pack_load;
#[cfg(test)]
mod pack_load_tests;
mod pipelines;
mod range_alloc;
pub mod shadow;
mod stats;
pub mod textures;

pub use stats::VoxelStats;

use arena::{Arena, Slice};
use glam::{Mat4, Vec3};
use mw_scene::voxel::shadow::{shadow_matrix, sun_casts_shadows};
use mw_scene::voxel::sky::SkyState;
use mw_scene::voxel::Frustum;
use pack::ShaderPack;
use std::collections::{HashMap, HashSet};
use textures::TileSet;
use wgpu::*;

/// Most chunks drawn per frame; further ones are dropped, farthest first.
pub const MAX_DRAWN: usize = 4096;
/// Most chunks drawn into the shadow map per frame.
pub const MAX_SHADOW: usize = 1024;
/// One chunk origin (xyz + pad) per draw in the origins storage buffer.
const ORIGIN_BYTES: u64 = 16;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Globals {
    view_proj: [f32; 16],
    inv_view_proj: [f32; 16],
    eye_time: [f32; 4],
    sun: [f32; 4],
    fog: [f32; 4],
    range: [f32; 4],
    zenith: [f32; 4],
    horizon: [f32; 4],
    light_vp: [f32; 16],
    shadow: [f32; 4],
}

#[derive(Default)]
struct GpuChunk {
    revision: u64,
    opaque: Option<Slice>,
    translucent: Option<Slice>,
    /// Short-lived models (dropped items) drawn with this chunk's opaque part;
    /// replaced as a whole every frame by `set_dynamic`.
    extra: Option<Slice>,
}

/// Revision of a chunk entry that exists only to carry dynamic models.
const PLACEHOLDER: u64 = u64::MAX;

pub struct VoxelRenderer {
    opaque: RenderPipeline,
    translucent: RenderPipeline,
    sky: RenderPipeline,
    globals: Buffer,
    origins: Buffer,
    groups: [BindGroup; 3],
    chunks: HashMap<[i32; 3], GpuChunk>,
    /// Chunks that currently hold dynamic models.
    dynamic_keys: Vec<[i32; 3]>,
    arena: Arena,
    /// Kept for copying chunk meshes into the arena.
    queue: Queue,
    opaque_draw: Vec<[i32; 3]>,
    opaque_draw_set: HashSet<[i32; 3]>,
    last_stats: VoxelStats,
    shadow: Option<shadow::Shadow>,
    shadow_draw: Vec<[i32; 3]>,
    shadow_on: bool,
    srgb: bool,
    /// Distance where fog starts and ends, in blocks.
    pub fog: [f32; 2],
    /// Optional sky override derived from the authoritative environment snapshot.
    pub sky_override: Option<SkyState>,
    pub pack_origin: String,
}

impl VoxelRenderer {
    /// Builds pipelines from `pack`. A pack that fails validation is replaced
    /// by the built-in baseline, and the reason is returned in the log line.
    pub fn new(
        device: &Device,
        queue: &Queue,
        format: TextureFormat,
        samples: u32,
        tiles: &TileSet,
        pack: &ShaderPack,
    ) -> Result<Self, String> {
        let limit = device.limits().max_texture_array_layers as usize;
        if tiles.layers.len() > limit {
            return Err(format!(
                "贴图 {} 层超过显卡纹理数组的 {limit} 层上限，需要分页驻留",
                tiles.layers.len()
            ));
        }
        let built = match pipelines::build(device, queue, format, samples, tiles, pack) {
            Err(e)
                if pack.tier == pack::Tier::High || pack.origin != ShaderPack::builtin().origin =>
            {
                eprintln!("着色器包 {} 不可用，改用内置基础档：{e}", pack.origin);
                let builtin = ShaderPack::builtin();
                (
                    pipelines::build(device, queue, format, samples, tiles, &builtin)?,
                    builtin,
                )
            }
            other => (other?, pack.clone()),
        };
        let (b, used) = built;
        Ok(Self {
            opaque: b.opaque,
            translucent: b.translucent,
            sky: b.sky,
            globals: b.globals,
            origins: b.origins,
            groups: b.groups,
            shadow: b.shadow,
            shadow_draw: vec![],
            shadow_on: false,
            chunks: HashMap::new(),
            dynamic_keys: Vec::new(),
            arena: Arena::default(),
            queue: queue.clone(),
            opaque_draw: vec![],
            opaque_draw_set: HashSet::new(),
            last_stats: VoxelStats::default(),
            srgb: format.is_srgb(),
            fog: [90., 150.],
            sky_override: None,
            pack_origin: used.origin,
        })
    }

    /// Writes per-frame uniforms and picks the chunks inside the view.
    pub fn prepare(
        &mut self,
        queue: &Queue,
        view_proj: Mat4,
        eye: Vec3,
        seconds: f32,
        sky: &SkyState,
    ) {
        let sky = self.sky_override.as_ref().unwrap_or(sky);
        let f = |c: [f32; 3], w: f32| [c[0], c[1], c[2], w];
        self.shadow_on = self.shadow.is_some() && sun_casts_shadows(sky.sun_dir);
        let light_vp = if self.shadow_on {
            shadow_matrix(eye, Vec3::from(sky.sun_dir), shadow::RADIUS, shadow::SIZE)
        } else {
            Mat4::IDENTITY
        };
        let globals = Globals {
            view_proj: view_proj.to_cols_array(),
            inv_view_proj: view_proj.inverse().to_cols_array(),
            eye_time: eye.extend(seconds).to_array(),
            sun: f(sky.sun_dir, sky.daylight),
            fog: f(sky.fog, 0.),
            range: [self.fog[0], self.fog[1], f32::from(self.srgb), 0.],
            zenith: f(sky.zenith, 0.),
            horizon: f(sky.horizon, 0.),
            light_vp: light_vp.to_cols_array(),
            shadow: [
                f32::from(self.shadow_on),
                1. / shadow::SIZE as f32,
                shadow::RADIUS,
                0.,
            ],
        };
        queue.write_buffer(&self.globals, 0, bytemuck::bytes_of(&globals));
        let frustum = Frustum::from_view_proj(view_proj);
        let centre =
            |k: &[i32; 3]| Vec3::new(k[0] as f32, k[1] as f32, k[2] as f32) * 16. + Vec3::splat(8.);
        let mut seen: Vec<([i32; 3], f32)> = self
            .chunks
            .iter()
            .filter(|(k, _)| {
                let o = k.map(|v| (v * 16) as f32);
                frustum.intersects_aabb(o, o.map(|v| v + 16.))
            })
            .map(|(k, _)| (*k, centre(k).distance_squared(eye)))
            .collect();
        let visible_chunks = seen.len();
        seen.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
        seen.truncate(MAX_DRAWN);
        // A chunk's position in this list is its slot in the origins buffer and
        // the first instance of its draw; translucent parts walk it backwards.
        self.opaque_draw = seen.iter().map(|s| s.0).collect();
        self.opaque_draw_set.clear();
        self.opaque_draw_set
            .extend(self.opaque_draw.iter().copied());
        let draw_calls = stats::count_chunk_draw_calls(self.opaque_draw.iter().map(|k| {
            let c = &self.chunks[k];
            (
                c.opaque.is_some(),
                c.extra.is_some(),
                c.translucent.is_some(),
            )
        }));
        let (arena_v, arena_i) = self.arena.used();
        self.last_stats = VoxelStats::from_counts(
            visible_chunks,
            self.opaque_draw.len(),
            draw_calls,
            self.arena.pages(),
            arena_v,
            arena_i,
        );
        let data: Vec<[f32; 4]> = seen
            .iter()
            .map(|(key, _)| {
                let o = key.map(|v| (v * 16) as f32);
                [o[0], o[1], o[2], 0.]
            })
            .collect();
        if !data.is_empty() {
            queue.write_buffer(&self.origins, 0, bytemuck::cast_slice(&data));
        }
        self.select_shadow_casters(queue, eye);
    }

    pub fn draw_sky(&self, pass: &mut RenderPass<'_>) {
        pass.set_pipeline(&self.sky);
        pass.set_bind_group(0, &self.groups[0], &[]);
        pass.draw(0..3, 0..1);
    }

    /// Records opaque chunks front to back, then translucent ones back to front.
    pub fn draw(&self, pass: &mut RenderPass<'_>) {
        for translucent in [false, true] {
            pass.set_pipeline(if translucent {
                &self.translucent
            } else {
                &self.opaque
            });
            pass.set_bind_group(0, &self.groups[0], &[]);
            pass.set_bind_group(1, &self.groups[1], &[]);
            pass.set_bind_group(2, &self.groups[2], &[]);
            if let Some(shadow) = &self.shadow {
                pass.set_bind_group(3, &shadow.group, &[]);
            }
            let mut bound = None;
            let mut record = |slot: usize, key: &[i32; 3]| {
                let chunk = &self.chunks[key];
                let parts = if translucent {
                    [chunk.translucent.as_ref(), None]
                } else {
                    [chunk.opaque.as_ref(), chunk.extra.as_ref()]
                };
                for part in parts.into_iter().flatten() {
                    if bound != Some(part.page) {
                        self.arena.bind(pass, part.page);
                        bound = Some(part.page);
                    }
                    let first = part.first_index;
                    pass.draw_indexed(
                        first..first + part.index_count,
                        part.base_vertex as i32,
                        slot as u32..slot as u32 + 1,
                    );
                }
            };
            if translucent {
                for (slot, key) in self.opaque_draw.iter().enumerate().rev() {
                    record(slot, key);
                }
            } else {
                for (slot, key) in self.opaque_draw.iter().enumerate() {
                    record(slot, key);
                }
            }
        }
    }
}
