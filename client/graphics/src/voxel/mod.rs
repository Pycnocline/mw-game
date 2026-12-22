//! Chunk-mesh drawing: upload by revision, frustum culling, sky and fog.
//! The caller owns the render pass; this type only records draws into it.
#[doc(hidden)]
mod air;
mod arena;
pub mod batch;
#[cfg(test)]
mod batch_tests;
pub mod block_icon;
mod chunk_store;
mod chunk_table;
mod clouds;
pub mod compose;
pub mod cull;
mod deferred;
mod dynamic;
pub mod effects;
mod facing;
#[cfg(test)]
mod facing_tests;
mod frame;
mod geometry_group;
mod gpu_buf;
mod heavens;
pub mod layers;
mod mirror;
mod motion;
pub mod pack;
pub mod pack_load;
#[cfg(test)]
mod pack_load_tests;
pub(crate) mod pipeline_set;
mod pipelines;
mod quads;
mod rain;
mod range_alloc;
mod select;
#[cfg(test)]
mod select_tests;
pub mod shadow;
mod shadow_cache;
#[cfg(test)]
mod shadow_cache_tests;
mod shadow_layer;
mod sky_probe;
mod stats;
pub mod textures;

pub(crate) use pipelines::origin_layout;
pub use stats::VoxelStats;

use crate::pipeline::Output;
use arena::Arena;
use batch::DrawIndexedIndirectArgs;
use chunk_table::ChunkTable;
use dynamic::DynamicRing;
use gpu_buf::GrowBuffer;
use mw_scene::voxel::sky::SkyState;
use pack::ShaderPack;
use textures::TileSet;
use wgpu::*;

/// Initial capacity hint for the growable chunk origins buffer (no longer truncates draws).
pub const INITIAL_DRAWN_CAP: usize = 4096;
/// One chunk origin (xyz + pad) per draw in the origins storage buffer.
const ORIGIN_BYTES: u64 = 16;
/// Byte size of one indirect indexed draw command.
const INDIRECT_BYTES: u64 = std::mem::size_of::<DrawIndexedIndirectArgs>() as u64;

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
    far_vp: [f32; 16],
    far: [f32; 4],
}

// 不支持间接执行的设备也不能创建带 INDIRECT 用途的缓冲。
struct IndirectBuffers {
    opaque: GrowBuffer,
    translucent: GrowBuffer,
}

/// 能放下 `count` 条绘制命令的间接参数缓冲，不够时自己变大。
fn indirect_buffer(device: &Device, label: &'static str, count: u64) -> GrowBuffer {
    let usage = BufferUsages::INDIRECT | BufferUsages::COPY_DST;
    GrowBuffer::new(device, label, INDIRECT_BYTES * count, usage)
}

impl IndirectBuffers {
    fn new(device: &Device) -> Self {
        Self {
            opaque: indirect_buffer(device, "opaque indirect", INITIAL_DRAWN_CAP as u64),
            translucent: indirect_buffer(device, "translucent indirect", 1024),
        }
    }
}

pub struct VoxelRenderer {
    layouts: pipeline_set::Layouts,
    pipelines: pipeline_set::PipelineSet,
    /// 时域超分用的另一套管线，输出格式不同。
    wide: Option<pipeline_set::PipelineSet>,
    /// 这一帧用哪一套。
    use_wide: bool,
    /// 正在用的着色器包，换输出格式时按它重编管线。
    pack: ShaderPack,
    globals: Buffer,
    /// 镜头参数，第 0 组的第二项。
    lens: Buffer,
    /// 最高档的天空和主光，第 0 组的其余几项。
    heavens: heavens::Heavens,
    /// 最高档的几何贴图，按需建。
    geometry: Option<deferred::Geometry>,
    origins: GrowBuffer,
    origin_layout: BindGroupLayout,
    /// 近处、远处两张阴影图各自的投射体。
    casters: [shadow_layer::ShadowLayer; 2],
    dynamic_origin_group: BindGroup,
    dynamic: DynamicRing,
    groups: [BindGroup; 3],
    chunks: ChunkTable,
    arena: Arena,
    /// Independent pool for translucent parts so strict back-to-front order stays batched.
    translucent_arena: Arena,
    /// Kept for copying chunk meshes into the arena.
    queue: Queue,
    /// 主画面的可见区块与批计划，跨帧沿用。
    selection: select::Selection,
    indirect: Option<IndirectBuffers>,
    last_stats: VoxelStats,
    /// 上一次 `prepare` 的剔除、排序、批计划、写缓冲耗时。
    prepare_times: [std::time::Duration; 4],
    shadow: Option<shadow::Shadow>,
    shadow_on: bool,
    /// Distance where fog starts and ends, in blocks.
    pub fog: [f32; 2],
    /// Optional sky override derived from the authoritative environment snapshot.
    pub sky_override: Option<SkyState>,
    rain: rain::Rain,
    /// 天空有没有露出来，决定云图画多细。
    sky_probe: sky_probe::SkyProbe,
    pub pack_origin: String,
    /// 开着的效果，低档和高档的着色器会看。
    pub effects: effects::Effects,
    /// 贴图槽位到纹理数组层的表，上传顶点时套用。
    layers: layers::LayerTable,
}

impl VoxelRenderer {
    /// Builds pipelines from `pack`. A pack that fails validation is replaced
    /// by the built-in baseline, and the reason is returned in the log line.
    pub fn new(
        device: &Device,
        queue: &Queue,
        output: Output,
        mdi: bool,
        tiles: &TileSet,
        pack: &ShaderPack,
    ) -> Result<Self, String> {
        let limit = device.limits().max_texture_array_layers as usize;
        let layers = layers::dedupe(tiles, limit);
        if layers.dropped > 0 {
            eprintln!(
                "贴图超过显卡纹理数组的 {limit} 层上限：{} 张不同的图画成缺失贴图",
                layers.dropped
            );
        }
        let tiles = &layers.set;
        let indices = quads::index_buffer(device);
        let built = match pipelines::build(device, queue, output, tiles, pack) {
            Err(e)
                if pack.tier != pack::Tier::Baseline
                    || pack.origin != ShaderPack::builtin().origin =>
            {
                eprintln!("着色器包 {} 不可用，改用内置基础档：{e}", pack.origin);
                let builtin = ShaderPack::builtin();
                (
                    pipelines::build(device, queue, output, tiles, &builtin)?,
                    builtin,
                )
            }
            other => (other?, pack.clone()),
        };
        let (b, used) = built;
        let origin_usage = BufferUsages::STORAGE | BufferUsages::COPY_DST;
        Ok(Self {
            layouts: b.layouts,
            pipelines: b.pipelines,
            wide: None,
            use_wide: false,
            globals: b.globals,
            lens: b.lens,
            heavens: b.heavens,
            geometry: None,
            origins: GrowBuffer::from_existing(
                b.origins,
                ORIGIN_BYTES * INITIAL_DRAWN_CAP as u64,
                "chunk origins",
                origin_usage,
            ),
            origin_layout: b.origin_layout,
            casters: shadow_layer::ShadowLayer::pair(device, mdi),
            dynamic_origin_group: b.dynamic_origin_group,
            dynamic: DynamicRing::new(device),
            layers: layers.table,
            groups: b.groups,
            shadow: b.shadow,
            shadow_on: false,
            chunks: ChunkTable::default(),
            arena: Arena::new("opaque vertex page", indices.clone()),
            translucent_arena: Arena::new("translucent vertex page", indices),
            queue: queue.clone(),
            selection: select::Selection::default(),
            indirect: mdi.then(|| IndirectBuffers::new(device)),
            last_stats: VoxelStats::default(),
            prepare_times: Default::default(),
            fog: [90., 150.],
            sky_override: None,
            rain: rain::Rain::default(),
            sky_probe: sky_probe::SkyProbe::new(device),
            pack_origin: used.origin.clone(),
            pack: used,
            effects: effects::Effects::ALL,
        })
    }

    /// 换着色器包，区块网格和贴图都保留。先建好新的再替换；出错时返回原因，继续用原来的。
    /// 编译在当前线程进行，期间画面会停一下。
    pub(crate) fn set_pack(
        &mut self,
        device: &Device,
        output: Output,
        pack: &ShaderPack,
    ) -> Result<(), String> {
        let memory = device.push_error_scope(ErrorFilter::OutOfMemory);
        let built = self.layouts.build(device, pack, output);
        let shadow = self.layouts.shadow_map(device, &self.queue, pack);
        if let Some(e) = pollster::block_on(memory.pop()) {
            return Err(e.to_string());
        }
        self.pipelines = built?;
        self.shadow = shadow;
        self.pack_origin = pack.origin.clone();
        self.pack = pack.clone();
        // 时域超分那套还是旧包的，等重新编译。
        self.wide = None;
        self.geometry = None;
        // 新的阴影图是空的，下一帧重画。
        self.casters.iter_mut().for_each(|c| c.cache.reset());
        Ok(())
    }

    /// 正在用的着色器档位；请求高档但不可用时会是基础档。
    pub fn tier(&self) -> pack::Tier {
        self.pack.tier
    }

    /// 正在用的包能用哪些功能。
    pub(crate) fn caps(&self) -> pack::Caps {
        self.pack.caps()
    }

    /// 换掉输出格式，着色器包不变。
    pub(crate) fn set_output(&mut self, device: &Device, output: Output) -> Result<(), String> {
        let pack = self.pack.clone();
        self.set_pack(device, output, &pack)
    }

    /// 后台编译新管线要用的布局和着色器包。
    pub(crate) fn recipe(&self) -> (pipeline_set::Layouts, ShaderPack) {
        (self.layouts.clone(), self.pack.clone())
    }

    /// 装上时域超分用的管线。区块网格、贴图和阴影图都保留。
    pub(crate) fn set_wide_pipelines(&mut self, set: pipeline_set::PipelineSet) {
        self.wide = Some(set);
    }

    /// 选定这一帧用的管线，在 `prepare` 之前调用。
    pub(crate) fn use_wide_pipelines(&mut self, on: bool) {
        self.use_wide = on && self.wide.is_some();
    }

    fn active(&self) -> &pipeline_set::PipelineSet {
        match &self.wide {
            Some(wide) if self.use_wide => wide,
            _ => &self.pipelines,
        }
    }
}
