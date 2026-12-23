//! 第一人称玩家手感：固定步长移动、体素碰撞、射线、挖掘、放置和快捷栏。
//!
//! 本包依赖 `glam`、`mw-coord` 和 `mw-world`（仅用于 [`WorldView`] 适配器）。世界通过 [`VoxelView`] 只读访问，玩家不直接写世界，
//! 挖掘和放置以命令形式在 [`FrameOutput`] 中交给唯一写入者。所有手感参数
//! 都在 [`PlayerConfig`] 里。

pub mod body;
mod body_report;
pub mod cell;
mod climb;
pub mod clock;
pub mod collide;
pub mod config;
pub mod cruise;
pub mod flight;
mod gravity;
pub mod hotbar;
mod inertia;
pub mod input;
pub mod interact;
pub mod look;
pub mod mining;
pub mod movement;
pub mod player;
pub mod ray;
mod swim;
pub mod taps;
pub mod testing;
pub mod view;
pub mod voxel;
pub mod world_view;

pub use body::{Body, Landing, StepReport};
pub use cell::{cell_at, CellVec};
pub use clock::FixedClock;
pub use collide::Aabb;
pub use config::{LiquidFeel, PlayerConfig, SurfaceFeel};
pub use cruise::{Cruise, CruiseConfig, CruiseLimit, Drive};
pub use hotbar::Hotbar;
pub use input::{FrameInput, MoveInput};
pub use interact::{right_click, RepeatTimer, UseAction};
pub use look::Look;
pub use mining::{crack_stage, Mining, MiningEvent};
pub use player::{Camera, Carried, FrameOutput, Player};
pub use ray::{raycast, Hit};
pub use taps::{DoubleTap, Sprint};
pub use view::{render_view, ViewMode, THIRD_PERSON_DISTANCE};
pub use voxel::{Bend, Medium, Surface, VoxelView};
pub use world_view::WorldView;
