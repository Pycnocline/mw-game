//! 世界运行时。模块独占自己的可变状态，透过有序事件和带版本的只读快照协作。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]

pub mod action;
pub mod actors_save;
mod command;
mod context;
mod erased;
mod hot;
mod joint;
pub mod local;
mod module;
mod paged;
mod persist;
pub mod profile;
mod region;
mod registry;
mod schedule;
mod store;
mod system;
mod world;

pub use command::{CommandError, RawCmd, Receipt};
pub use context::Context;
pub use hot::{Batch as HotBatch, Clock as HotClock, Hot};
pub use module::{
    resolve_packs, BuildError, Builder, MissingPackPolicy, Module, ModuleSet, PackDep, PackError,
    PackManifest, PackPlan, PackRequirements, RequiredPack, RequirementMismatch, SavedPacks,
    SemVer, WorldConfig, ENGINE_VERSION, PACK_REQUIREMENTS_VERSION, SAVED_PACKS_RECORD_KEY,
};
pub use mw_save::{
    load_all, save_all, Persist, Reader, SaveError as StoreError, StateStore, Writer,
};
// 按页读写记录域，供不直接依赖存档层的玩法模块使用。
/// 世界坐标类型与取用它的读写函数，给不直接依赖 `mw-coord` 的玩法包用。
pub use mw_coord::{
    coord, coord3, delta, delta3, from_i64, hash_bits, put, put3, shift, take, take3, Coord,
};
pub use mw_save::paged::PageLedger;
pub use mw_save::paged_entries::{read_records, write_records};
pub use paged::{PagedState, SavedPage};
pub use persist::{read_saved_packs, LoadReport, SaveError};
pub use region::{
    step_shards, Par, RegionGrid, RegionId, Shard, SimPool, ThreadBudget, ThreadMode, WorldWorkers,
};
mod world_events;
pub use registry::*;
mod remap;
pub use action::{Checked, Domain, Ledger, Pin, Place, Reason, Reject, ResKey, Scope, ScopeKey};
pub use remap::NameRemap;
pub use store::*;
pub use system::{Stage, System, Wake};
pub use world::{GroupCmd, Part, RunError, SteadyContext, SteadySpan, StepReport, World};
pub use world_events::{BlockPlaced, BlockRemoved, ChunkLoaded, ChunkUnloaded};

/// 进程内存档，可为回放、无窗口运行器与临时存档提供独立的域集合。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MemoryStore(std::collections::BTreeMap<String, Vec<u8>>);

impl StateStore for MemoryStore {
    fn read_state(&mut self, domain: &str) -> Result<Option<Vec<u8>>, StoreError> {
        Ok(self.0.get(domain).cloned())
    }

    fn write_state(&mut self, domain: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.0.insert(domain.into(), bytes.to_vec());
        Ok(())
    }
}

pub mod sites;

#[cfg(test)]
mod runtime_tests;
