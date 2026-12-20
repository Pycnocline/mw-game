//! 按操作表顺序提交各域暂存差量，供单机宿主与测试使用。

use crate::base::BaseStages;
use crate::table::{spec, CONTAINERS, DROPS, PLAYER, TERRAIN};
use crate::OpKind;
use mw_mod_containers::Containers;
use mw_mod_drops::DropsSystem;
use mw_mod_player::PlayersState;
use mw_mod_terrain::{TerrainState, TerrainWrite};

/// 各域的可写状态。服务端宿主在各系统的 `command_as` 里自行解码并调各域 `commit`，
/// 不使用本结构。
pub struct BaseHosts<'a> {
    /// 玩家状态表。
    pub players: &'a mut PlayersState,
    /// 地形存储。
    pub terrain_store: &'a mut dyn TerrainWrite,
    /// 地形域状态。
    pub terrain: &'a mut TerrainState,
    /// 容器状态。
    pub containers: &'a mut Containers,
    /// 掉落系统。
    pub drops: &'a mut DropsSystem,
}

/// 按 `kind` 的应用顺序提交各域差量。各域 `commit` 对已核对的修订不可失败。
pub fn commit(stages: BaseStages, kind: OpKind, hosts: &mut BaseHosts<'_>, now_ms: u64) {
    let BaseStages {
        mut player,
        mut terrain,
        mut containers,
        mut drops,
    } = stages;
    for &domain in spec(kind).apply {
        match domain {
            PLAYER => mw_mod_player::commit(hosts.players, std::mem::take(&mut player), now_ms),
            TERRAIN => {
                let stage = std::mem::take(&mut terrain);
                mw_mod_terrain::commit(&mut *hosts.terrain_store, hosts.terrain, &stage, now_ms);
            }
            CONTAINERS => {
                let stage = std::mem::take(&mut containers);
                mw_mod_containers::commit(hosts.containers, stage, now_ms);
            }
            DROPS => mw_mod_drops::commit(hosts.drops, std::mem::take(&mut drops), now_ms),
            _ => {}
        }
    }
}
