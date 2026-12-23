//! Voxel rendering data shared by the world and the graphics backend.
//!
//! Everything here is plain data and pure functions: no window, GPU handle or
//! task framework. The backend only consumes [`ChunkMesh`] values; any mesher
//! can feed it by converting its output (see `docs` in the graphics crate).
pub mod actor_anim;
pub mod actor_humanoid;
mod actor_legs;
pub mod actor_mesh;
pub mod actor_tip;
pub mod actors;
pub mod atmosphere;
pub mod convert;
pub mod creature;
pub mod cross;
pub mod daylight;
pub mod drops;
pub mod energy;
pub mod figure;
pub mod finishes;
pub mod frustum;
pub mod glow;
pub mod held;
pub mod lamps;
pub mod light;
pub mod mesh;
pub mod mist;
pub mod models;
pub mod monitor;
pub mod mood;
pub mod particles;
pub mod parts;
pub mod parts_spec;
pub mod plume;
pub mod rain;
pub mod residency;
pub mod resource;
pub mod rig;
pub mod shadow;
pub mod skirt;
pub mod sky;
pub mod slots;
pub mod space;
pub mod submerged;
mod tint;
pub mod vehicle_mesh;
pub mod vertex;
pub mod world_mesh;

pub use frustum::Frustum;
pub use mesh::{ChunkMesh, MeshPart};
pub use space::{Bounds, Placement, RingBend, SpaceId};
pub use vertex::ChunkVertex;

/// Edge length of a chunk in blocks.
pub const CHUNK: i32 = 16;
