//! 按操作表顺序提交各域暂存差量，供单机宿主与测试使用。

use super::table::{spec, CONTAINERS, DIET, ENVIRONMENT, PLAYER, TERRAIN, VITALS};
use super::{LifeKind, LifeStages};
use crate::base::BaseHosts;
use mw_mod_diet::Diets;
use mw_mod_environment::EnvironmentState;
use mw_mod_vitals::VitalsState;

/// 各域的可写状态：基础四域加体征、饮食、环境。服务端宿主在各系统的 `command_as` 里
/// 自行解码并调各域 `commit`，不使用本结构。
pub struct LifeHosts<'a> {
    /// 基础四域。
    pub base: BaseHosts<'a>,
    /// 体征状态表。
    pub vitals: &'a mut VitalsState,
    /// 饮食状态。
    pub diet: &'a mut Diets,
    /// 环境状态。
    pub env: &'a mut EnvironmentState,
}

/// 按 `kind` 的应用顺序提交各域差量。各域 `commit` 对已核对的修订不可失败。
pub fn commit_life(stages: LifeStages, kind: LifeKind, hosts: &mut LifeHosts<'_>, now_ms: u64) {
    let LifeStages {
        base,
        vitals,
        diet,
        env,
    } = stages;
    let (mut player, mut terrain) = (Some(base.player), Some(base.terrain));
    let (mut boxes, mut vitals, mut diet) = (Some(base.containers), Some(vitals), Some(diet));
    for &domain in spec(kind).apply {
        match domain {
            PLAYER => mw_mod_player::commit(
                hosts.base.players,
                player.take().unwrap_or_default(),
                now_ms,
            ),
            TERRAIN => {
                let stage = terrain.take().unwrap_or_default();
                let b = &mut hosts.base;
                mw_mod_terrain::commit(&mut *b.terrain_store, b.terrain, &stage, now_ms);
            }
            CONTAINERS => mw_mod_containers::commit(
                hosts.base.containers,
                boxes.take().unwrap_or_default(),
                now_ms,
            ),
            VITALS => {
                mw_mod_vitals::commit(hosts.vitals, vitals.take().unwrap_or_default(), now_ms)
            }
            DIET => mw_mod_diet::commit(hosts.diet, diet.take().unwrap_or_default(), now_ms),
            ENVIRONMENT => mw_mod_environment::commit(hosts.env, &env),
            _ => {}
        }
    }
}
