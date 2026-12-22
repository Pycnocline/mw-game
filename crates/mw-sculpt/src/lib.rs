//! 无头体素雕刻规则库：选区、几何、模式、遮罩、剪贴板、历史撤销与笔刷会话。
//!
//! 本包只依赖 `mw-world`，不含渲染、网络、线程或墙钟调用，
//! 单人游戏与独立服务端共用同一套确定性规划与提交规则。
#![warn(missing_docs)]
#![forbid(unsafe_code)]

pub mod clipboard;
pub mod history;
pub mod ops;
pub mod ops_move;
pub mod pattern;
pub mod region;
pub mod session;
mod session_history;
mod session_ops;
mod session_tools;
pub mod shapes;
pub mod terrain;
pub mod world_ops;

pub use clipboard::Clipboard;
pub use history::{Change, EditRecord, History, DEFAULT_MAX_HISTORY};
pub use ops::{distr, plan_faces, plan_hollow, plan_overlay, plan_replace, plan_set, plan_walls};
pub use ops_move::{plan_line, plan_move, plan_stack};
pub use pattern::{resolve_block, Mask, Pattern};
pub use region::{contract, expand, inset, outset, shift, Direction, Region};
pub use session::{BrushKind, SculptSession};
pub use shapes::{plan_cylinder, plan_pyramid, plan_sphere};
pub use terrain::{plan_drain, plan_naturalize, plan_smooth};
pub use world_ops::{
    check_bounds, check_region_bounds, check_region_size, commit_edits, EditSummary, SculptError,
    SculptWorld, WorldAdapter, MAX_ABS_XZ, MAX_ABS_Y, MAX_EDIT_CELLS, MAX_HEIGHT, MAX_RADIUS,
    MAX_SMOOTH_ITERATIONS,
};
