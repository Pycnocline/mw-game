//! 进食、开门与睡觉的规划：把发令玩家、目标附近地形、体征、饮食与环境拷成自有视图，
//! 经 `mw_actions::life::run_life` 核对，不改任何状态。
//!
//! 视图要求 `'static`，借不到宿主，所以每次请求拷一份只含所需内容的副本；构造成本与世界大小无关。
//! 睡觉按单机的两步走：单人在线视为全员入睡，先要求跳夜，被拒（白天、天气不允许）就退一步只绑定重生点；
//! 其他玩家也在线时直接只绑定，服务端暂无“睡着”状态，不替别人决定跳夜。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::command::{chunk_of_block, AuthorityCommand};
use super::death::env_stub;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::BaseViews;
use mw_actions::life::{run_life, LifeAction, LifeRequest, LifeStages, LifeViews};
use mw_actions::Outcome;
use mw_mod_player::{Mode, PlayerRead};
use mw_mod_vitals::VitalsState;
use mw_runtime::action::{Pin, Reject, Scope, ScopeKey};
use mw_session::{OpId, PlayerId};
use mw_world::ChunkPos;

/// 通过核对、等待提交的生命类操作。
pub(super) struct Planned {
    pub(super) out: Outcome<LifeStages>,
    /// 回执里的目标区块。
    pub(super) chunk: ChunkPos,
}

impl AuthorityState {
    pub(super) fn plan_life(
        &mut self,
        ticket: &[u8; 32],
        who: (PlayerId, OpId),
        cmd: &AuthorityCommand,
    ) -> Result<Planned> {
        let (player, op) = (who.0, who.1);
        let now = self.started.elapsed().as_millis() as u64;
        self.ensure_player(player, ticket, now)?;
        let mut expect = Vec::new();
        let (action, cells) = match *cmd {
            AuthorityCommand::Eat { slot } => {
                let eat_ms = self
                    .players
                    .state
                    .core(player.0)
                    .and_then(|c| c.survival.inv.get(usize::from(slot)))
                    .map(|s| {
                        let key = &self.players.state.registry().get(s.item).key;
                        self.diets.food_eat_ms(key)
                    })
                    .unwrap_or(1600);
                if !self.diets.can_eat_at(player.0, self.world.now_ms(), eat_ms) {
                    bail!("eating too fast");
                }
                (LifeAction::Eat { slot }, Vec::new())
            }
            AuthorityCommand::Door {
                lower,
                expect_chunk_rev,
            } => {
                let mut up = lower;
                up[1] = up[1].checked_add(1).ok_or_else(|| anyhow!("bad door"))?;
                if expect_chunk_rev != 0 {
                    let c = chunk_of_block(&lower);
                    let key = ScopeKey::Chunk([c.x, c.y, c.z]);
                    expect.push(Pin {
                        scope: Scope {
                            domain: TERRAIN_ID,
                            key,
                        },
                        rev: expect_chunk_rev,
                    });
                }
                // 开门改地形，上下两半所在区块都要有编辑权。
                for c in [lower, up] {
                    let chunk = chunk_of_block(&c);
                    self.grants
                        .can_edit(ticket, chunk)
                        .ok_or_else(|| anyhow!("chunk access denied"))?;
                }
                (LifeAction::Door { lower }, vec![lower, up])
            }
            AuthorityCommand::Sleep { bed } => {
                let all_asleep = self.all_asleep_with(player);
                (LifeAction::Sleep { bed, all_asleep }, vec![bed])
            }
            _ => bail!("not a life command"),
        };
        let first = self.run_views(player, op, action, &expect, &cells)?;
        let out = match (first, action) {
            (Err(Reject::Invalid(_)), LifeAction::Sleep { bed, .. }) => {
                let bind = LifeAction::Sleep {
                    bed,
                    all_asleep: false,
                };
                self.run_views(player, op, bind, &expect, &cells)?
            }
            (first, _) => first,
        };
        let chunk = cells.first().map_or(ChunkPos::new(0, 0, 0), chunk_of_block);
        Ok(Planned {
            out: out.map_err(|r| anyhow!("rejected: {r:?}"))?,
            chunk,
        })
    }

    /// 构造各域副本并跑一次 `run_life`。外层 `Err` 是准备阶段失败，内层是域的拒绝。
    fn run_views(
        &mut self,
        player: PlayerId,
        op: OpId,
        action: LifeAction,
        expect: &[Pin],
        cells: &[[i32; 3]],
    ) -> Result<Result<Outcome<LifeStages>, Reject>> {
        let snap = self.players.snap(player, self.player_position(player));
        let core = snap
            .core(player.0)
            .ok_or_else(|| anyhow!("player missing"))?;
        let feet = core.pose.pos;
        let creative = core.mode == Mode::Creative;
        // 距脚底过远的目标直接拒绝，限制拷贝范围。
        let reach = f64::from(mw_actions::reach::block_reach()) + 3.0;
        if cells
            .iter()
            .any(|c| (0..3).any(|k| (f64::from(c[k]) + 0.5 - feet[k]).abs() > reach))
        {
            bail!("out of reach");
        }
        let snapshot = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .ok_or_else(|| anyhow!("terrain unavailable"))?
            .1;
        let around = |k: usize, pad: i32| {
            let at = feet[k].floor() as i32;
            let all = cells.iter().map(|c| c[k]).chain([at]);
            (
                all.clone().min().unwrap_or(at) - 2,
                all.max().unwrap_or(at) + pad,
            )
        };
        let (lo, hi): (Vec<_>, Vec<_>) = (0..3).map(|k| around(k, 5)).unzip();
        let terrain = LocalTerrain::gather(
            snapshot,
            &self.block_table,
            &self.chunk_revs,
            [lo[0], lo[1], lo[2]],
            [hi[0], hi[1], hi[2]],
        );
        let boxes = self.chests.snap(&[]);
        let drops = DropsSnap::new(None, 0);
        let mut vitals = VitalsState::new(self.vitals.state.config().clone());
        let rec = *self
            .vitals
            .rec(player.0)
            .ok_or_else(|| anyhow!("vitals missing"))?;
        vitals.insert(player.0, rec, 0);
        let diet = self.diets.view(player.0, creative);
        let env = match action {
            LifeAction::Sleep { .. } => self.wildlife.environment_state_mut().clone(),
            _ => env_stub()?,
        };
        let views = LifeViews {
            base: BaseViews {
                player: &snap,
                terrain: &terrain,
                containers: &boxes,
                drops: &drops,
                gate: &mw_runtime::action::OpenGate,
            },
            vitals: &vitals,
            diet: &diet,
            env: &env,
        };
        let req = LifeRequest {
            player: player.0,
            op: op.0,
            now_ms: self.world.now_ms(),
            seq: op.0,
            action,
            expect: expect.to_vec(),
        };
        Ok(run_life(&views, &req))
    }
}
