//! Chunk-mesh drawing: upload, culling, sky and fog. Only records draws; the caller owns the render pass.
mod air;
mod arena;
pub mod batch;
#[cfg(test)]
mod batch_tests;
#[cfg(test)]
mod catalog;
#[cfg(test)]
pub(crate) use catalog::shader_sources;
pub mod block_icon;
mod chunk_store;
mod chunk_table;
mod clear;
mod clouds;
pub mod compose;
mod crack;
pub mod cull;
mod deferred;
mod dynamic;
pub mod effects;
mod energy;
mod facing;
#[cfg(test)]
mod facing_tests;
mod frame;
mod geometry_group;
mod gpu_buf;
mod heavens;
mod indirect;
mod init;
mod lamp_maps;
pub mod layers;
mod mirror;
pub(crate) mod monitor;
mod motion;
mod movers;
pub(crate) mod overdraw;
pub mod pack;
pub mod pack_load;
#[cfg(test)]
mod pack_load_tests;
#[cfg(test)]
mod pack_tests;
mod pack_tiles;
mod particles;
pub(crate) mod parts;
mod peeks;
pub(crate) mod pipeline_set;
mod pipelines;
mod plume;
mod quads;
mod rain;
mod range_alloc;
mod rebase;
mod select;
#[cfg(test)]
mod select_tests;
pub mod shadow;
mod shadow_cache;
#[cfg(test)]
mod shadow_cache_tests;
mod shadow_layer;
mod sky_probe;
mod spaces;
mod stained;
mod stats;
pub mod surface;
pub(crate) mod surface_array;
#[cfg(test)]
mod surface_tests;
mod swap;
pub mod textures;
mod water;

pub(crate) use pipelines::origin_layout;
pub use spaces::ShadowPace;
pub use stats::VoxelStats;

use crate::pipeline::Output;
use arena::Arena;
use chunk_table::ChunkTable;
use dynamic::DynamicRing;
use gpu_buf::GrowBuffer;
use indirect::{indirect_buffer, IndirectBuffers};
use mw_scene::voxel::sky::SkyState;
use pack::ShaderPack;
use wgpu::*;
/// Initial capacity of the growable chunk origins buffer.
pub const INITIAL_DRAWN_CAP: usize = 4096;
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
    far_vp: [f32; 16],
    far: [f32; 4],
    /// 以视点为原点，见 [`crate::view::Lens::eye_proj`]。
    eye_proj: [f32; 16],
    inv_eye_proj: [f32; 16],
    /// xyz 手里亮着的东西在哪里，w 它的亮度 0..1（方块光级除以 15），0 为没有。
    held: [f32; 4],
    /// x、z：渲染原点，以 4096 格为单位，见 [`crate::origin`]；w：帧序号，见 [`crate::view::View::turn`]。
    origin: [i32; 4],
    /// 镜头旁边的载具，见 [`spaces::Spaces::cabin`]；半边长的 w 为 0 时没有。
    cabin: [f32; 16],
    cabin_half: [f32; 4],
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
    /// 这一帧写进 `globals` 的内容。
    globals_now: Globals,
    /// 镜头参数，第 0 组的第二项。
    lens: Buffer,
    /// 最高档的天空和主光，第 0 组的其余几项。
    heavens: heavens::Heavens,
    /// 最高档的几何贴图，按需建。
    geometry: Option<deferred::Geometry>,
    water: water::Wet,
    /// 冰和玻璃的贴图，画面里有时才建。
    clear: Option<clear::Clear>,
    clear_failed: bool,
    origins: GrowBuffer,
    origin_layout: BindGroupLayout,
    /// 近处、远处两张阴影图各自的投射体。
    casters: [shadow_layer::ShadowLayer; 2],
    dynamic_origin_group: BindGroup,
    dynamic: DynamicRing,
    /// 主画面里不画、只投影子和照进水面的模型：第一人称时自己的身体。
    unseen: DynamicRing,
    /// 上面两份模型在金属、积水、玻璃这些反光面里的样子。
    movers: movers::Movers,
    parts: parts::Parts,
    groups: [BindGroup; 3],
    /// 材质图，只有最高档读。
    surfaces: surface_array::Surfaces,
    chunks: ChunkTable,
    spaces: spaces::Spaces,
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
    /// 手里拿着的光源：世界坐标和亮度 0..1。每帧由调用方给，亮度 0 时画面和没有它一样。
    pub hand_lamp: [f64; 4],
    /// Distance where fog starts and ends, in blocks.
    pub fog: [f32; 2],
    /// Optional sky override derived from the authoritative environment snapshot.
    pub sky_override: Option<SkyState>,
    cloud_clock: clouds::Clock,
    rain: rain::Rain,
    energy: energy::Energy,
    plumes: plume::Plumes,
    particles: particles::Particles,
    crack: crack::Crack,
    /// 天空有没有露出来，决定云图画多细。
    sky_probe: sky_probe::SkyProbe,
    pub pack_origin: String,
    /// 渲染原点。区块表、水面这些按减过它的坐标记。
    origin: crate::origin::Origin,
    /// 开着的效果，低档和高档的着色器会看。
    pub effects: effects::Effects,
    /// 贴图槽位到纹理数组层的表，上传顶点时套用。
    layers: layers::LayerTable,
    /// 建渲染器时请求的包没能用上的原因。
    fallback: Option<String>,
}
