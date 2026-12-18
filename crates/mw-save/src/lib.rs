//! 世界存档：只保存玩家改过的区块和世界元数据，其余区块由种子重新生成。
//!
//! 边界：本包只依赖 `mw-world`，不认识具体的地形生成器。生成器相关的记录（出生点、
//! 保底点等）由调用方编码成文本，放进 [`WorldMeta::records`]。存储实现藏在
//! [`ChunkStore`] trait 之后，目录存档 [`DirStore`] 是默认实现，可整体替换。
//!
//! 方块编号只在一次登记顺序下有意义，所以存档写名称表，读档时按名称换成当前编号，
//! 增删方块或调整登记顺序都不会让旧存档错位。

mod codec;
mod error;
mod meta;
mod region;
mod source;
mod store;

pub use codec::{decode_chunk, encode_chunk};
pub use error::SaveError;
pub use meta::{WorldMeta, FORMAT_VERSION};
pub use source::SavedSource;
pub use store::{ChunkStore, DirStore};
