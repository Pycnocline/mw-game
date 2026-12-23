//! 联机权威端的单维玩家检查点。按稳定玩家号读取，仅在世界批次内预写。
//!
//! 宿主持有世界目录的独占写锁，先 `DirStore::begin_batch`，把同一边界的
//! 世界修改和玩家快照交给各自的存储，最后 `ChunkStore::flush`。任一步失败
//! 都应放弃这批修改，提交结果不明时重新打开世界。跨分片物品交接另需交接日志。
#![forbid(unsafe_code)]
#![warn(missing_docs)]

mod armor_wire;
mod codec;
#[cfg(test)]
mod codec_tests;
mod grid_wire;
mod inv_wire;
mod inventory;
mod shards;

/// 主维度标识，旧分片和新玩家的默认所在维度。
pub const MAIN_DIMENSION: &str = codec::MAIN_DIMENSION;
/// 每名玩家最多记住几个维度的离开位置。
pub const MAX_REMEMBERED: usize = codec::MAX_AT;

pub use inv_wire::{decode_inv, encode_inv, MAX_INV_BYTES};
use mw_coord::Coord;

use mw_items::{ItemRegistry, PlayerInv, PlayerProgress};
use mw_save::generation::{DirIo, SaveIo};
use mw_save::{DirStore, SaveError, StateStore};
use mw_session::PlayerId;
use std::fmt;

/// 单维权威端上的当前模式，两套背包不随切换交换存档身份。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 生存。
    Survival,
    /// 创造。能否进入该模式由宿主授权。
    Creative,
}

/// 主维度的个人重生点。绑定的床仍需在重生前由宿主确认。
#[derive(Clone, Debug, PartialEq)]
pub struct Respawn {
    /// 脚底位置，单位为方块。
    pub position: [f64; 3],
    /// 绑定床的方块坐标。
    pub bed: Option<[Coord; 3]>,
}

/// 同一权威边界取得的一名玩家的完整快照。运行期句柄必须来自本世界物品表。
#[derive(Clone, Debug, PartialEq)]
pub struct PlayerState {
    /// 持久身份，不能用连接号或显示名。
    pub player: PlayerId,
    /// 该玩家私有状态的单调修订。任一字段变化都须递增，不能回绕。
    pub revision: u64,
    /// 主维度脚底坐标，单位为方块。
    pub position: [f64; 3],
    /// 水平朝向，弧度。
    pub yaw: f32,
    /// 俯仰角，弧度。
    pub pitch: f32,
    /// 无个人重生点时使用世界出生点。
    pub respawn: Option<Respawn>,
    /// 权威模式。
    pub mode: Mode,
    /// 生存背包和装备。
    pub survival: PlayerInv,
    /// 创造背包和装备。
    pub creative: PlayerInv,
    /// 当前生命值，死亡时保留零值。
    pub health: u32,
    /// 剩余氧气毫秒数。
    pub air_ms: u32,
    /// 饮食模块保存的私有记录，由该模块负责解释。
    pub diet: Vec<u8>,
    /// 玩家所在维度标识（如 `base:overworld`）；`position` 与朝向属于该维度。
    /// 背包、模式、生命等其余状态各维度共用，重生点仍属主维度。
    pub dimension: String,
    /// 玩家上次离开各维度时的脚底位置，键为维度标识，按键升序；换回该维度时优先落在那里。
    /// 版本 3 起写入，更早的分片读作空。
    pub at: Vec<(String, [f64; 3])>,
    /// 玩家历练与铭刻候选池序号（非默认值时写入可选尾段，旧版分片读作全零）。
    pub progress: PlayerProgress,
}

/// 分片读写失败。不能把损坏、缺件或校验不通过当成首次登录。
#[derive(Debug)]
pub enum PlayerError {
    /// 文件、格式或校验错误。
    Save(SaveError),
    /// 提交的权威快照不合法。
    Invalid(String),
    /// 同批重复、修订倒退或同号异文。
    Conflict(PlayerId),
    /// 未开启可写的代文件批次，或提交依据的世界代已变化。
    WrongBatch,
}

impl From<SaveError> for PlayerError {
    fn from(error: SaveError) -> Self {
        Self::Save(error)
    }
}

impl fmt::Display for PlayerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Save(error) => error.fmt(f),
            Self::Invalid(why) => write!(f, "玩家快照无效：{why}"),
            Self::Conflict(id) => write!(f, "玩家 {} 的快照修订冲突", id.0),
            Self::WrongBatch => f.write_str("玩家快照需要匹配的可写世界批次"),
        }
    }
}

impl std::error::Error for PlayerError {}

/// 玩家存储只消费服务端快照。提交点归世界存档，预写成功不能作为交接回执。
pub trait PlayerStore {
    /// 按恢复的世界代读取。仅从未保存过该玩家时返回 `None`。
    fn load(&self, player: PlayerId) -> Result<Option<PlayerState>, PlayerError>;

    /// 预写相对于 `base_generation` 的全部脏玩家，单个批次只能发布一份索引。
    /// 相同修订和内容的重试无副作用。失败时调用方须中止整个世界批次。
    fn stage(self, base_generation: u64, changes: &[PlayerState]) -> Result<(), PlayerError>;
}

/// 玩家分片索引域。两种后端都写它，没有即还没存过任何玩家。
pub const INDEX_DOMAIN: &str = "authority-players";

/// 声明玩家分片放在别处的状态域，内容由对应后端解释。
pub const BACKEND_DOMAIN: &str = "player-backend";

/// 使用世界目录下 `players/` 和世界批次内的一个索引域。
pub struct LocalPlayers<'a> {
    world: &'a mut DirStore,
    items: &'a ItemRegistry,
    index: shards::Index,
}

impl<'a> LocalPlayers<'a> {
    /// 读取已恢复世界的索引，不打开离线玩家分片。仅支持代文件布局。
    /// 世界声明了别的后端时拒绝，避免两处各写一份。
    pub fn open(world: &'a mut DirStore, items: &'a ItemRegistry) -> Result<Self, PlayerError> {
        if world.read_state(BACKEND_DOMAIN)?.is_some() {
            return Err(PlayerError::Invalid("世界的玩家分片不在文件后端".into()));
        }
        let index = open_index(world)?;
        Ok(Self {
            world,
            items,
            index,
        })
    }
}

impl PlayerStore for LocalPlayers<'_> {
    fn load(&self, player: PlayerId) -> Result<Option<PlayerState>, PlayerError> {
        let Some(entry) = self.index.get(player) else {
            return Ok(None);
        };
        let io = DirIo::open_readonly(self.world.dir().join("players"))?;
        entry.load(&io, self.items, player).map(Some)
    }

    fn stage(self, base_generation: u64, changes: &[PlayerState]) -> Result<(), PlayerError> {
        let next = next_generation(self.world, base_generation)?;
        if changes.is_empty() {
            return Ok(());
        }
        let io = DirIo::new(self.world.dir().join("players"))?;
        publish(self.world, self.items, self.index, io, next, changes)
    }
}

/// 同一套索引与编码，分片字节存进调用方给的 [`SaveIo`]（如数据库适配包）。
/// `fsync_dir` 返回时，本次写入的分片必须已经持久。
pub struct BlobPlayers<'a, Io: SaveIo> {
    world: &'a mut DirStore,
    items: &'a ItemRegistry,
    index: shards::Index,
    io: &'a mut Io,
}

impl<'a, Io: SaveIo> BlobPlayers<'a, Io> {
    /// 读取已恢复世界的索引。后端与世界是否匹配由后端自己核对。
    pub fn open(
        world: &'a mut DirStore,
        items: &'a ItemRegistry,
        io: &'a mut Io,
    ) -> Result<Self, PlayerError> {
        let index = open_index(world)?;
        Ok(Self {
            world,
            items,
            index,
            io,
        })
    }
}

impl<Io: SaveIo> PlayerStore for BlobPlayers<'_, Io> {
    fn load(&self, player: PlayerId) -> Result<Option<PlayerState>, PlayerError> {
        let entry = self.index.get(player);
        entry
            .map(|e| e.load(&*self.io, self.items, player))
            .transpose()
    }

    fn stage(self, base_generation: u64, changes: &[PlayerState]) -> Result<(), PlayerError> {
        let next = next_generation(self.world, base_generation)?;
        if changes.is_empty() {
            return Ok(());
        }
        publish(self.world, self.items, self.index, self.io, next, changes)
    }
}

fn open_index(world: &mut DirStore) -> Result<shards::Index, PlayerError> {
    let generation = world.generation().ok_or(PlayerError::WrongBatch)?;
    Ok(match world.read_state(shards::DOMAIN)? {
        None => shards::Index::default(),
        Some(bytes) => shards::Index::decode(&bytes, generation)?,
    })
}

fn next_generation(world: &DirStore, base: u64) -> Result<u64, PlayerError> {
    let next = world.batch_generation().ok_or(PlayerError::WrongBatch)?;
    if world.generation() != Some(base) || next <= base || next == u64::MAX {
        return Err(PlayerError::WrongBatch);
    }
    Ok(next)
}

fn publish(
    world: &mut DirStore,
    items: &ItemRegistry,
    index: shards::Index,
    mut io: impl SaveIo,
    next: u64,
    changes: &[PlayerState],
) -> Result<(), PlayerError> {
    if let Some(bytes) = index.prepare(&mut io, items, next, changes)? {
        world.write_state(shards::DOMAIN, &bytes)?;
    }
    Ok(())
}
