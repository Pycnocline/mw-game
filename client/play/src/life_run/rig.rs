//! 一次生命类请求的执行：构造各域视图、`run_life` 核对、`commit_life` 提交。

use super::LifeDomains;
use crate::actions::LOCAL_PLAYER;
use mw_actions::base::{BaseHosts, BaseViews};
use mw_actions::life::{commit_life, run_life, LifeAction, LifeHosts, LifeRequest, LifeViews};
use mw_actions::HandoffKind;
use mw_items::ItemRegistry;
use mw_mod_containers::Containers;
use mw_mod_environment::EnvironmentState;
use mw_mod_player::PlayersState;
use mw_mod_terrain::{BreakSpec, TerrainRead, TerrainState, TerrainWrite};
use mw_runtime::action::Reject;
use mw_world::BlockId;
use std::sync::Arc;

/// 一次请求要用的宿主侧状态：读用快照，写落到这里的可写部分。
pub(crate) struct Rig<'a> {
    pub players: &'a mut PlayersState,
    pub terrain: &'a (dyn TerrainRead + 'static),
    pub store: &'a mut dyn TerrainWrite,
    pub tstate: &'a mut TerrainState,
    pub boxes: &'a mut Containers,
    /// 睡觉用的环境状态；其余操作不碰环境，给 `None`。
    pub env: Option<&'a mut EnvironmentState>,
}

/// 通过的请求的回执与交接类别。
pub(crate) struct Done {
    pub output: Vec<u8>,
    #[allow(dead_code)]
    pub handoff: Option<HandoffKind>,
}

/// 不含任何格的地形，供只动体征与饮食的请求使用。
struct NoTerrain;

impl TerrainRead for NoTerrain {
    fn block(&self, _: [i32; 3]) -> Option<BlockId> {
        None
    }
    fn chunk_rev(&self, _: [i32; 3]) -> Option<u64> {
        None
    }
    fn break_spec(&self, _: BlockId) -> Option<BreakSpec> {
        None
    }
    fn solid(&self, _: [i32; 3]) -> bool {
        false
    }
    fn block_id(&self, _: &str) -> Option<BlockId> {
        None
    }
}

struct NoWriter;

impl TerrainWrite for NoWriter {
    fn set(&mut self, _: [i32; 3], _: BlockId) {}
}

impl LifeDomains {
    /// 核对并提交一条请求。被拒绝时没有任何状态改变。
    pub fn execute(
        &mut self,
        rig: Rig<'_>,
        action: LifeAction,
        now_ms: u64,
    ) -> Result<Done, Reject> {
        self.op += 1;
        let req = LifeRequest {
            player: LOCAL_PLAYER,
            op: self.op,
            now_ms,
            seq: self.op,
            action,
            expect: Vec::new(),
        };
        let Rig {
            players,
            terrain,
            store,
            tstate,
            boxes,
            env,
        } = rig;
        let env: &mut EnvironmentState = match env {
            Some(env) => env,
            None => &mut self.env_stub,
        };
        let out = {
            let views = LifeViews {
                base: BaseViews {
                    player: &*players,
                    terrain,
                    containers: &*boxes,
                    drops: &self.drops,
                    gate: &mw_runtime::action::OpenGate,
                },
                vitals: &self.vitals,
                diet: &self.diet,
                env: &*env,
            };
            run_life(&views, &req)?
        };
        let mut hosts = LifeHosts {
            base: BaseHosts {
                players,
                terrain_store: store,
                terrain: tstate,
                containers: boxes,
                drops: &mut self.drops,
            },
            vitals: &mut self.vitals,
            diet: &mut self.diet,
            env,
        };
        commit_life(out.stages, action.kind(), &mut hosts, now_ms);
        Ok(Done {
            output: out.output,
            handoff: out.handoff,
        })
    }

    /// 只动体征与饮食、不碰地形的请求，玩家状态由调用方给（进食要背包）。
    pub fn light_with(
        &mut self,
        players: &mut PlayersState,
        items: &Arc<ItemRegistry>,
        action: LifeAction,
        now_ms: u64,
    ) -> Result<Done, Reject> {
        let mut boxes = Containers::new(items.clone());
        let mut tstate = TerrainState::default();
        let rig = Rig {
            players,
            terrain: &NoTerrain,
            store: &mut NoWriter,
            tstate: &mut tstate,
            boxes: &mut boxes,
            env: None,
        };
        self.execute(rig, action, now_ms)
    }

    /// 同 [`Self::light_with`]，没有玩家状态。
    pub fn light(
        &mut self,
        items: &Arc<ItemRegistry>,
        action: LifeAction,
        now_ms: u64,
    ) -> Result<Done, Reject> {
        let mut players = PlayersState::new(items.clone());
        self.light_with(&mut players, items, action, now_ms)
    }
}
