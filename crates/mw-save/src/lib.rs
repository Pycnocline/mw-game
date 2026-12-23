//! 世界存档：只保存玩家改过的区块和世界元数据，其余区块由种子重新生成。
//!
//! - 职责：保存与读取改过的区块、世界元数据（[`WorldMeta`]），以及经 [`StateStore`] 按域名存取的其他状态。
//! - 不做：不认识具体的地形生成器；不解释状态域的内容，只做整体换名写入和校验。
//! - 依赖边界：运行时只依赖 `mw-world`（见 `Cargo.toml`）；`mw-worldgen` 只作开发依赖，供测试生成地形。
//!
//! 生成器相关的记录（出生点、保底点等）由调用方编码成文本，放进 [`WorldMeta::records`]。存储实现藏在
//! [`ChunkStore`] trait 之后，目录存档 [`DirStore`] 是默认实现，可整体替换。
//!
//! 方块以外的状态（机器库存、燃料、物流标签表等）经 [`StateStore`] 按域名存取，持有者实现
//! [`Persist`]；本包不认识其内容，只管整体换名写入和校验。
//!
//! 方块编号只在一次登记顺序下有意义，所以存档写名称表，读档时按名称换成当前编号，
//! 增删方块或调整登记顺序都不会让旧存档错位。
#![warn(missing_docs)]

pub mod background;
pub mod backup;
pub use backup_link::create_backup_background;
mod backup_dirs;
mod backup_link;
mod bgstore;
mod bytes;
pub mod checksum;
mod chunks;
mod codec;
mod dimflush;
mod dimscope;
mod environment;
mod error;
mod fork;
pub mod generation;
mod gens;
mod gens_flush;
mod gens_fork;
mod gens_ops;
pub mod inspect;
pub mod manage;
mod meta;
pub mod paged;
pub mod paged_entries;
mod region;
pub mod region_v2;
mod region_v2_io;
mod source;
mod state;
mod store;

pub use bytes::{decode_entries, encode_entries, Reader, Writer};
pub use checksum::{fast_checksum64, fnv1a_32, ChecksumAlgo};
pub use codec::{decode_chunk, encode_chunk};
pub use environment::{EnvironmentSave, ENVIRONMENT_DOMAIN};
pub use error::SaveError;
pub use gens::{is_stub as is_generational_stub, STUB as GENERATIONAL_STUB};
pub use gens_ops::read_world_meta;
pub use meta::{WorldMeta, FORMAT_VERSION};
pub use region::{
    decode as decode_region, decode_chain as decode_region_chain, encode as encode_region_v1,
    encode_v2 as encode_region_v2,
};
pub use source::SavedSource;
pub use state::{
    decode as decode_state, encode_v2 as encode_state_v2, load_all, save_all, Persist, StateStore,
};
pub use store::{ChunkStore, DirStore};
