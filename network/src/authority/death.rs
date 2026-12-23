//! 服务端伤害与死亡的规划：体征域判定，死后在同一次提交里办完遗物，与单机行为一致。
//!
//! 流程只在宿主内存里推演，不改任何状态（提交见 `death_commit`）：
//! 1. 在只含这一名玩家的体征副本上经 `run_life` 的 `Damage` 扣血，体征域给出是否死亡与死亡序号；
//! 2. 死了就在副本（已是死亡状态）上经 `run_life` 的 `Die` 办遗物：生存模式放一个遗物箱并搬走背包，
//!    创造模式只标记；放不下的留在背包。落点按 `death_site` 选，用服务端权威位姿，
//!    掉出世界（脚底低于 y=1）的死亡与单机一样改在世界出生点；
//! 3. 没有可用落点（或没登记箱子方块）时改走 `death_scatter`，物品作为掉落物散在原地。
//!
//! 伤害与遗物合成一份体征差量（修订加一），避免“死了没办”的中间态；无法办完时整次拒绝。
//! `plan_tick` 与伤害共用这套规划：推进里的死亡同样在本次提交办完遗物，饮食随体征同一步推进。

use super::act_terrain::LocalTerrain;
use super::act_views::DropsSnap;
use super::death_commit::{HurtPlan, Step};
use super::death_query::DeathNotice;
use super::death_scatter;
use super::death_site::{self, OnlyCell};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, ensure, Result};
use mw_actions::base::BaseViews;
use mw_actions::life::{run_life, LifeAction, LifeRequest, LifeStages, LifeViews};
use mw_journal::Handoff;
use mw_mod_diet::Diets;
use mw_mod_drops::DROPS_ID;
use mw_mod_environment::EnvironmentState;
use mw_mod_player::Mode;
use mw_mod_vitals::{DamageSource, Surroundings, VitalsState};
use mw_session::PlayerId;
use mw_world::environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS};

/// 环境域的默认空视图，只为凑齐 `LifeViews`。
pub(super) fn env_stub() -> Result<EnvironmentState> {
    let day = Environment::new(DEFAULT_DAY_MS).map_err(|e| anyhow!("environment: {e:?}"))?;
    Ok(EnvironmentState::new(day, WeatherRegistry::new(), 0))
}

fn request(player: PlayerId, now_ms: u64, action: LifeAction) -> LifeRequest {
    LifeRequest {
        player: player.0,
        op: 0,
        now_ms,
        seq: 0,
        action,
        expect: Vec::new(),
    }
}

impl AuthorityState {
    /// 推演对 `player` 的一次伤害；不改状态。玩家不在场、已死亡或点数为 0 时拒绝。
    ///
    /// 创造模式下除 [`DamageSource::Command`] 外一律免伤，返回空计划。
    pub(super) fn plan_hurt(
        &self,
        player: PlayerId,
        amount: u32,
        cause: DamageSource,
    ) -> Result<HurtPlan> {
        ensure!(amount > 0, "damage must be positive");
        let rec = *self
            .vitals
            .rec(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        ensure!(!rec.is_dead(), "player already dead");
        let core = self
            .players
            .state
            .core(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        if core.mode == Mode::Creative && cause != DamageSource::Command {
            return Ok(HurtPlan::default());
        }
        let (amount, wear_raw) = super::death_armor::mitigate_damage(self, player, amount, cause);
        self.plan_hit(player, LifeAction::Damage { amount, cause }, wear_raw)
    }

    /// 推演 `player` 在 `dt_ms` 游戏毫秒里的体征与饮食推进，期间周围情况 `env` 不变。
    pub(super) fn plan_tick(
        &self,
        player: PlayerId,
        dt_ms: u32,
        env: Surroundings,
        activity: mw_mod_diet::Activity,
    ) -> Result<HurtPlan> {
        ensure!(
            self.vitals.rec(player.0).map(|r| r.is_dead()) == Some(false),
            "player absent or dead"
        );
        let tick = LifeAction::Tick {
            dt_ms,
            env,
            sprinting: activity.sprint_mm > 0 || activity.sprint_jumps > 0,
            activity,
        };
        self.plan_hit(player, tick, None)
    }

    /// 伤害或推进：体征域判定，死了就接着办遗物。
    fn plan_hit(
        &self,
        player: PlayerId,
        action: LifeAction,
        wear_raw: Option<u32>,
    ) -> Result<HurtPlan> {
        let rec = *self
            .vitals
            .rec(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        let before_hp = rec.health();
        let core = self
            .players
            .state
            .core(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        let mut plan = HurtPlan::default();
        let now = self.world.now_ms();
        let diet = self.diets.view(player.0, core.mode == Mode::Creative);
        let env = env_stub()?;
        let mut scratch = VitalsState::new(self.vitals.state.config().clone());
        scratch.insert(player.0, rec, now);
        let cause = super::death_query::cause_of(&scratch, player.0, &action);
        let snap = self.players.snap(player, None);
        let empty_terrain = LocalTerrain::gather(
            self.terrain_snapshot()?,
            &self.block_table,
            &self.chunk_revs,
            [0; 3],
            [-1; 3],
        );
        let boxes = self.chests.snap(&[]);
        let drops = DropsSnap::new(None, 0);
        let views = LifeViews {
            base: BaseViews {
                player: &snap,
                terrain: &empty_terrain,
                containers: &boxes,
                drops: &drops,
                gate: &mw_runtime::action::OpenGate,
            },
            vitals: &scratch,
            diet: &diet,
            env: &env,
        };
        let out = run_life(&views, &request(player, now, action))
            .map_err(|r| anyhow!("vitals action rejected: {r:?}"))?;
        plan.steps = vec![Step {
            vitals: Some((out.stages.vitals.clone(), None)),
            diet: Some(out.stages.diet.clone()),
            ..Step::default()
        }];
        mw_mod_vitals::commit(&mut scratch, out.stages.vitals, now);
        let [_, died, seq @ ..] = out.output.as_slice() else {
            bail!("unexpected damage receipt");
        };
        let hit_landed = *died != 0
            || scratch
                .rec(player.0)
                .is_some_and(|r| r.health() < before_hp);
        if *died != 0 {
            let seq = u64::from_le_bytes(seq.try_into().map_err(|_| anyhow!("damage receipt"))?);
            plan.died = true;
            self.plan_relic(player, (seq, cause), scratch, &mut plan)?;
        }
        if let (true, Some(raw)) = (hit_landed, wear_raw) {
            super::death_armor::apply_armor_wear(self, player, raw, &mut plan.steps[0].player)?;
        }
        Ok(plan)
    }

    pub(super) fn terrain_snapshot(&self) -> Result<&TerrainSnapshot> {
        self.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map(|(_, s)| s)
            .ok_or_else(|| anyhow!("terrain unavailable"))
    }

    /// 在已死亡的体征副本上办遗物，把结果并进 `plan`。
    fn plan_relic(
        &self,
        player: PlayerId,
        (seq, cause): (u64, DamageSource),
        scratch: VitalsState,
        plan: &mut HurtPlan,
    ) -> Result<()> {
        let core = self
            .players
            .state
            .core(player.0)
            .ok_or_else(|| anyhow!("player not present"))?;
        let survival = core.mode == Mode::Survival;
        // 权威位姿：在线位置验证过的脚底位置，没有则用玩家表里的位姿；掉出世界改在出生点。
        let feet = self
            .player_position(player)
            .map_or(core.pose.pos, |f| f.map(f64::from));
        let base = if feet[1] < 1.0 {
            self.world_spawn()
        } else {
            feet
        };
        let home = base.map(|c| c.floor() as i32);
        let reach = death_site::MAX_RING + 2;
        let (lo, hi) = (home.map(|c| c - reach), home.map(|c| c + reach + 2));
        let terrain = LocalTerrain::gather(
            self.terrain_snapshot()?,
            &self.block_table,
            &self.chunk_revs,
            lo,
            hi,
        );
        let wants = survival && !death_scatter::belongings(self, player).is_empty();
        let site = wants
            .then(|| death_site::find(self, player, home, &terrain))
            .flatten();
        let frame = site.and_then(|s| death_site::frame(home, s, &terrain));
        let site = site.filter(|_| frame.is_some());
        let shown = frame.unwrap_or(home);
        let cells = death_site::near(shown);
        let boxes = self.chests.snap(&cells);
        let terrain = OnlyCell::new(terrain, shown, site);
        // 位姿一律用上面选定的权威位置；落点在邻域外时给规划看移过的位置，只用于选格。
        let seen = match frame {
            Some(f) if f != home => f.map(|c| c as f32 + 0.5),
            _ => base.map(|c| c as f32),
        };
        let snap = self.players.snap(player, Some(seen));
        let drops = DropsSnap::new(None, self.world.revision(DROPS_ID).unwrap_or(0));
        let diet = Diets::new();
        let env = env_stub()?;
        let views = LifeViews {
            base: BaseViews {
                player: &snap,
                terrain: &terrain,
                containers: &boxes,
                drops: &drops,
                gate: &mw_runtime::action::OpenGate,
            },
            vitals: &scratch,
            diet: &diet,
            env: &env,
        };
        let now = self.world.now_ms();
        let req = request(player, now, LifeAction::Die { seq });
        let out = run_life(&views, &req).map_err(|r| anyhow!("death rejected: {r:?}"))?;
        let LifeStages {
            base: relic,
            vitals,
            ..
        } = out.stages;
        let [13, state, rest @ ..] = out.output.as_slice() else {
            bail!("unexpected death receipt");
        };
        let mut notice = DeathNotice {
            seq,
            relic: None,
            moved: 0,
            cause,
        };
        // 第一步总带体征写入与通知；遗物箱、散落的第一种物品并进同一步。
        let mut first = Step {
            vitals: Some((vitals, Some(notice))),
            // 推进里死亡时，同一步里的饮食推进不能丢。
            diet: plan.steps.first().and_then(|s| s.diet.clone()),
            ..Step::default()
        };
        let mut rest_steps = Vec::new();
        if *state == 2 {
            let at: [i32; 3] = std::array::from_fn(|i| {
                i32::from_le_bytes(rest[i * 4..i * 4 + 4].try_into().unwrap_or([0; 4]))
            });
            ensure!(Some(at) == site, "relic landed off the chosen site");
            notice.relic = Some(at);
            notice.moved = u32::from_le_bytes(rest[12..16].try_into()?);
            first.player = relic.player;
            first.terrain = relic.terrain.iter().collect();
            first.containers = relic.containers;
            first.handoff = Handoff::Relic;
        } else if survival {
            // 没放成箱：散在原地；散不下的种类留在身上，只标记已办。
            let mut steps =
                death_scatter::plan(self, player, [base[0], base[1] + 0.5, base[2]])?.into_iter();
            if let Some(s) = steps.next() {
                first.player = s.player;
                first.drops = s.drops;
                first.handoff = s.handoff;
            }
            rest_steps = steps.collect();
        }
        first.vitals = first.vitals.map(|(v, _)| (v, Some(notice)));
        plan.steps = std::iter::once(first).chain(rest_steps).collect();
        plan.notice = Some(notice);
        Ok(())
    }
}
