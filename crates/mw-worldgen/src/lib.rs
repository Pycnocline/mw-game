//! 种子确定性的地形与世界生成。
//!
//! 全部算法只用整数，结果由种子、生成器版本和坐标决定，与线程数、区块加载顺序无关。
//! 各来源（高度、气候、矿床）和阶段（地形、洞穴、矿床、树木）都在 trait 之后，可单独替换。
//! 通过 [`mw_world::ChunkSource`] 接入体素世界，生成器本身不依赖图形或运行框架。
#![allow(missing_docs)] // 待补文档，补完改为 warn，见 Issue 556

pub mod access;
pub mod biome;
pub mod cave_aquifer;
pub mod cave_basalt;
mod cave_corridor;
pub mod cave_flora;
pub mod cave_geode;
pub mod cave_graph;
pub mod cave_karst;
mod cave_karst_geom;
pub mod cave_mask;
pub mod cave_pipeline;
pub mod cave_tectonic;
pub mod cave_thermal;
pub mod cave_zones;
pub mod caves;
pub mod climate;
pub mod columns;
pub mod decor;
pub mod decor_stage;
pub mod dimension;
pub mod dispatch;
pub mod envelope;
pub mod fault_ore_hook;
pub mod flat;
pub mod fluid_markers;
pub mod fluids;
pub mod generator;
pub mod guarantee;
mod harvest;
pub mod hash;
pub mod land;
pub mod landforms;
pub mod late_caves;
pub mod late_landmarks;
pub mod late_terrain;
pub mod lattice;
pub mod lava;
pub mod lava_v2;
pub mod newworld;
pub mod ores;
pub mod outcrop;
pub mod outer;
pub mod palette;
mod palette_fluid;
pub mod portal_carve;
mod portal_geom;
pub mod portals;
pub mod province;
pub mod rare_ore;
mod relief;
pub mod scatter;
pub mod spawn;
pub mod specialty;
pub mod stages;
mod starter;
mod strata;
pub mod support;
pub mod surface_ctx;
pub mod terrain;
pub mod tree_growth;
pub mod tree_shapes;
pub mod trees;
pub mod v2_dispatch;
pub mod versioning;
pub mod vista;
pub mod water_tone;
pub mod world_biome_catalog_later;
pub mod world_misc_later;
pub mod world_region_environments;
pub mod world_terrain_generation_later;

pub use access::{digest, ChunkAccess, Slab};
pub use dispatch::{SerialDispatch, WorkDispatch};
pub use flat::{FLAT_PRESET, FLAT_SURFACE};
pub use fluids::LatticeFields;
pub use generator::{GenCtx, Stage, WorldGen};
pub use hash::{seed_from_text, GENERATOR_VERSION};
pub use late_caves::LateCaveStage;
pub use late_terrain::{LateBlocks, LateTerrainStage};
pub use newworld::{
    decode_overrides, encode_overrides, new_world, new_world_with, restore_world, NewWorld,
};
pub use palette::Palette;
pub use spawn::{find_spawn, Reject, Spawn, SpawnFailure, SpawnPreset};
pub use starter::{starter_sites, StarterOre};
pub use vista::Vista;
