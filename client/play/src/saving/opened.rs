//! 起局结果：区块来源、玩家位置与存档句柄。

use super::Saving;
use crate::player_motion::PlayerMotionSave;
use crate::player_record::PlayerRecordLoad;
use glam::DVec3;
use mw_runtime::profile::WorldProfile;
use mw_runtime::{SavedPacks, WorldWorkers};
use mw_world::{BlockPos, ChunkSource};
use mw_worldgen::versioning::GeneratorPin;
use std::sync::Arc;

/// 起局所需：区块来源、玩家脚底位置，以及存档（有存档目录时）。
pub struct Opened {
    /// 这一局实际用的种子：读档时是存档里的，新开时是传入的。
    pub seed: i64,
    pub source: Arc<dyn ChunkSource + Send + Sync>,
    pub feet: DVec3,
    /// 从 `player.motion` 解码或旧档迁移的完整运动状态（新世界为 `None`）。
    pub player_motion: Option<PlayerMotionSave>,
    /// 出生点的脚底位置，/spawn 回到这里。
    pub spawn: DVec3,
    /// 存档里的玩家自定义重生点（没有时为 `None`）。
    pub respawn: Option<DVec3>,
    /// 存档里绑定的床铺坐标（没有时为 `None`）。
    pub respawn_bed: Option<BlockPos>,
    pub saving: Option<Saving>,
    pub player_record: PlayerRecordLoad,
    /// 这个世界的类型：读档时是存档里的（没有记录视为稳定），新开时是传入的。
    pub profile: WorldProfile,
    /// 按实际世界配置建立，后续步骤继续复用。
    pub workers: WorldWorkers,
    /// 存档钉选的生成器版本与预设；新世界用当前默认。
    pub pin: GeneratorPin,
    /// 经策略校验后与当前计划合并的已装玩法包记录（含休眠包）。
    pub saved_packs: SavedPacks,
}
