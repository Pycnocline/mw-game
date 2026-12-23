//! 爆炸域：引信、连锁和冲击波，状态域 `base:blast` v1。
//!
//! 同一刻起爆的炸药合成一股冲击波，从各炸药的位置一起向外传：每穿过一格就扣掉这一格的阻力，
//! 剩余强度最高的格子先处理（按强度分桶的多源最短路），所以每格只在强度变大时才重算，
//! 几万个炸药的计算量取决于炸到的体积，不取决于炸药个数。波会绕过挡住它的方块，厚墙挡得住。
//!
//! 本域不写格子。[`BlastState::advance`] 在宿主实现的 [`BlastRead`] 上推进，产出 [`Blown`]，
//! 由宿主核对当下的方块后交地形域提交，并决定掉落。只依赖游戏时间：每 [`STEP_MS`] 一步，
//! 每步处理的格数有上限，大爆炸分成许多步向外扩，结果与帧率、调度间隔无关。
#![deny(missing_docs)]
#![forbid(unsafe_code)]

mod cell;
mod chain;
mod codec;
mod crowd;
mod entity;
mod fresh;
mod hold;
mod page;
mod rules;
mod spoils;
mod state;
mod wave;

#[cfg(test)]
mod tests;

pub use cell::{classify, is_plain_building, BlastRead, Cell, CellKind, ChunkCells};
pub use chain::{DEFAULT_SPEED, MAX_SPEED};
pub use codec::{decode_v1, encode_v1, STATE_VERSION};
pub use entity::{Exposure, Hit};
pub use rules::Rules;
pub use spoils::Spoils;
pub use state::{BlastState, Blown};

/// 方块世界坐标。
pub type Pos = [mw_runtime::Coord; 3];

/// 爆炸域的稳定标识。
pub const BLAST_ID: &str = "base:blast";
/// 炸药方块的名称。
pub const CHARGE_BLOCK: &str = "base:tnt";
/// 引信正在烧的炸药，点着的那一个换成它发光示警。
pub const CHARGE_LIT_BLOCK: &str = "base:tnt_lit";
/// 步长，游戏毫秒。
pub const STEP_MS: u64 = 50;
/// 一次调度（含补算）至多推进的步数，余下的欠时留给下一次。
pub const MAX_STEPS: u32 = 4;
/// 每步至多传播的格数。
pub const CELLS_PER_STEP: usize = 8192;
/// 每步至多起爆的炸药数，更多的顺延到下一步。
pub const CHARGES_PER_STEP: usize = 4096;
/// 手动点燃的引信时长，留给玩家跑开。
pub const HAND_FUSE_MS: u64 = 4000;
/// 信号点燃的引信时长。
pub const SIGNAL_FUSE_MS: u64 = 100;
/// 引信至多这么长，更长的按它算。
pub const MAX_FUSE_MS: u64 = 24 * 60 * 60 * 1000;
/// 一片波至多铺开的区块数。铺满后不再向外，新到期的炸药等它传完再另起一片。
pub const MAX_PAGES: usize = 8192;

/// 本模块的包清单。只描述包自己；方块名在底座命名空间里登记，由宿主装配。
pub const MANIFEST: mw_runtime::PackManifest = mw_runtime::PackManifest {
    id: "blast",
    version: mw_runtime::SemVer::new(0, 2, 0),
    engine_min: mw_runtime::SemVer::new(0, 2, 0),
    deps: &[],
    conflicts: &[],
    namespaces: &["blast"],
    domains: &[BLAST_ID],
};
