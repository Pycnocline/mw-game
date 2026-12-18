//! 体素世界核心：方块注册、区块存储、加载规划、变更事件和网格数据。
//!
//! 本包不依赖任何图形、窗口或运行框架库，也不依赖其他项目模块。
//! 地形生成、渲染、玩家和机器都通过下面的小接口接入：
//! - [`BlockRegistry`]：按编号查询方块属性。
//! - [`BlockAccess`]：只读查询世界中的方块。
//! - [`ChunkSource`]：按区块坐标提供初始内容（地形生成实现它）。
//! - [`ChunkMesher`]：把区块变成纯顶点数据（渲染器消费它）。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod block;
pub mod chunk;
pub mod coords;
pub mod face;
pub mod fluid;
pub mod fluid_def;
pub mod fluid_mesh;
pub mod fluid_sim;
pub mod gravity;
pub mod greedy;
pub mod light;
pub mod loader;
pub mod lod;
pub mod lod_view;
pub mod machine_blocks;
pub mod mesh;
pub mod mount;
pub mod names;
pub mod parts;
pub mod shape_mesh;
pub mod special;
pub mod state;
pub mod support;
pub mod tilt;
pub mod tint;
pub mod vault_blocks;
mod vault_table;
pub mod world;
mod world_share;

pub use block::{BlockDef, BlockId, BlockRegistry, Registry, AIR, UNBREAKABLE, WHITE};
pub use chunk::Chunk;
pub use coords::{BlockPos, ChunkPos, Face, LocalPos, CHUNK_SIZE, CHUNK_VOLUME};
pub use fluid::{flow_vector, fluid_at, level_height, submerged_in, surface_y, SOURCE_HEIGHT};
pub use fluid_def::{FluidContact, FluidInfo, FluidKindDef, FluidSpec};
pub use fluid_sim::FluidSim;
pub use gravity::{Fall, Gravity};
pub use greedy::GreedyMesher;
pub use light::{apply_region, compute_region, FloodLight, LightEngine, RegionLight};
pub use loader::{ChunkLoader, ChunkSource, LoadPlan};
pub use lod::LodMesher;
pub use lod_view::CoarseView;
pub use machine_blocks::{machine_block_glow, machine_block_names, register_machine_blocks};
pub use mesh::{
    ChunkMesh, ChunkMesher, FaceCullMesher, MeshData, Vertex, FLAG_EMISSIVE, FLAG_LIQUID_SURFACE,
    FLAG_WAVING,
};
pub use mount::support_face;
pub use names::{IdRemap, NameTable};
pub use parts::{connection_mask, parts_boxes, rotate_arm, Arms, PartBox, PartsShape};
pub use state::{merge_slab, placement_index, Aabb, Placement, Shape, StateInfo, StateKind, UNITS};
pub use support::{can_stand, Broke, Support};
pub use tilt::Tilt;
pub use tint::TintField;
pub use vault_blocks::{register_vault_blocks, vault_block_names};
pub use world::{BlockAccess, Light, LightData, World, WorldEvent};
pub use world_share::SharedChunk;
