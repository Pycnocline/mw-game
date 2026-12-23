//! 实时服的底座生物与天气。仅模拟线程推进和存档，网络线程只递交授权请求。
mod admin;
mod blast;
mod client;
mod crew;
mod deaths;
mod domain;
mod fall;
mod feet;
#[cfg(feature = "combat")]
mod hostile;
mod hurt;
mod kinds;
mod limits;
pub use limits::WildlifeLimits;
mod pasture;
mod physics;
mod physics_view;
pub(super) use physics_view::PhysicsBlocks;
mod service;
mod streams;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_blast;
#[cfg(test)]
mod tests_crew;
#[cfg(test)]
mod tests_domain;
#[cfg(test)]
mod tests_physics;
mod vehicles;
pub(super) mod village;
mod wire;

use super::AuthorityGrants;
use anyhow::{anyhow, ensure, Context, Result};
use domain::{deltas, read_actor_group, run_actors, run_env};
use mw_mod_actors::{decode_group, encode_group, ActorsRead, ActorsState, Op as ActorOp};
use mw_mod_environment::{EnvironmentState, Op as EnvOp};
use mw_runtime::{ActorDelta, ActorSpec, Residency, StateStore};
use mw_save::ENVIRONMENT_DOMAIN;
use mw_wire::EnvironmentSync;
use mw_world::{
    environment::{Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS},
    ChunkPos,
};
use std::collections::BTreeSet;
use streams::{runtime_chunk, Streams};

pub use client::{WildActor, WildlifeClient, WildlifeView};
pub(super) use wire::Query;
pub(crate) const REQUEST: &[u8; 4] = b"MWE1";

/// 底座内置的最简被动游走生物种类名称。
const WANDERER: &str = "base:wanderer";
const WANDERER_SPEC: ActorSpec = ActorSpec {
    half_width_mm: 350,
    height_mm: 1200,
    speed_mm_s: 1400,
    residency: Residency::Persistent,
};

/// 环境、被动生物与物理的服务端宿主。三者的状态分别由各自的域包独占，
/// 这里只做接线：每次变更都经域的 `check`、`apply`、`commit`。
pub(super) struct Wildlife {
    actors: ActorsState,
    env: EnvironmentState,
    /// 环境同步帧的镜像，修订恒为域修订加一（与旧实现从 1 起步一致），每次提交后经
    /// [`Self::refresh_environment`] 刷新。
    sync: EnvironmentSync,
    streams: Streams,
    loaded: BTreeSet<ChunkPos>,
    physics: physics::PhysicsHost,
    blast: blast::BlastHost,
    crews: crew::CrewHost,
    /// 正在乘载具的玩家与载具编号；只在内存里，重启后都算下了船。
    riders: std::collections::BTreeMap<u64, u64>,
    /// 各活跃生物的受伤序号，任何伤害源均递增，销毁时清理。
    hurt_seqs: std::collections::BTreeMap<u64, u16>,
    /// 近期击杀记录，经 `MWE1/D` 区分死亡与卸载。
    deaths: deaths::RecentDeaths,
    pub(super) village: village::Village,
}

impl Wildlife {
    /// 只带底座生物种类的开档。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn open(
        store: &mut dyn StateStore,
        seed: i64,
        now: u64,
        positions: &BTreeSet<ChunkPos>,
        limits: WildlifeLimits,
    ) -> Result<Self> {
        Self::open_with(store, seed, now, positions, limits, &[])
    }

    /// 开档，并在底座游走者之后登记选装玩法包的生物种类。
    pub(super) fn open_with(
        store: &mut dyn StateStore,
        seed: i64,
        now: u64,
        positions: &BTreeSet<ChunkPos>,
        limits: WildlifeLimits,
        kinds: &[(&str, ActorSpec)],
    ) -> Result<Self> {
        let all = kinds::with_base(kinds);
        let template = ActorsState::new(seed as u64, &all).map_err(anyhow::Error::msg)?;
        let raw = read_actor_group(store)?;
        let mut actors =
            decode_group(&template, |d| raw.get(d).cloned()).map_err(anyhow::Error::msg)?;
        // 旧档的时钟可能落在当前游戏时刻之前：跳过那段，不补走。
        run_actors(&mut actors, ActorOp::Resume { clock_ms: now })
            .map_err(|e| anyhow!("actor clock {e}"))?;
        let env = match store.read_state(ENVIRONMENT_DOMAIN)? {
            Some(bytes) => Environment::from_bytes(&bytes).map_err(anyhow::Error::msg)?,
            None => {
                let mut e = Environment::new(DEFAULT_DAY_MS).map_err(anyhow::Error::msg)?;
                e.set_time_of_day(TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS));
                e
            }
        };
        let weather = WeatherRegistry::new();
        ensure!(
            weather.get(env.weather()).is_some(),
            "unknown saved weather"
        );
        let env = EnvironmentState::new(env, weather, seed as u64);
        let outside: BTreeSet<_> = actors
            .book()
            .active()
            .map(|a| wire::chunk(a.pose.pos_mm))
            .filter(|p| !positions.contains(p))
            .collect();
        for pos in outside {
            run_actors(
                &mut actors,
                ActorOp::Park {
                    region: runtime_chunk(pos),
                },
            )
            .map_err(|e| anyhow!("actor park {e}"))?;
        }
        let table = actors.names().names().to_vec();
        let mut streams = Streams::new(limits, table)?;
        let initial: Vec<_> = actors
            .book()
            .active()
            .copied()
            .map(ActorDelta::Spawned)
            .collect();
        streams.publish(actors.book(), &initial);
        let mut host = Self {
            actors,
            sync: EnvironmentSync {
                revision: env.rev() + 1,
                env: env.env().clone(),
            },
            env,
            streams,
            loaded: BTreeSet::new(),
            physics: physics::PhysicsHost::open(store, now)?,
            blast: blast::BlastHost::open(store, now)?,
            crews: crew::CrewHost::open(store)?,
            riders: Default::default(),
            hurt_seqs: Default::default(),
            deaths: Default::default(),
            village: village::Village::open(store)?,
        };
        for &pos in positions {
            host.load(pos);
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        for (name, bytes) in encode_group(&self.actors_to_save()) {
            store.write_state(name, &bytes)?;
        }
        store.write_state(ENVIRONMENT_DOMAIN, &self.env.env().to_bytes())?;
        self.village.save(store)?;
        self.physics.save(store)?;
        self.blast.save(store)?;
        self.crews.save(store)
    }

    /// 环境域状态，供跨域编排（睡觉跳夜）直接核对与提交；改完须调 [`Self::refresh_environment`]。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(super) fn environment_state_mut(&mut self) -> &mut EnvironmentState {
        &mut self.env
    }

    /// 当前环境，供选装玩法包的宿主读取天气与时刻。
    #[cfg_attr(not(feature = "farm"), allow(dead_code))]
    pub(in crate::authority) fn environment(&self) -> &Environment {
        self.env.env()
    }

    /// 按当前天气表判断现在是否夜里。
    pub(in crate::authority) fn is_night(&self) -> bool {
        use mw_mod_environment::EnvironmentRead;
        self.env.env().view(self.env.weather()).is_night
    }

    /// 从环境域状态刷新同步帧镜像：修订取域修订加一。
    pub(super) fn refresh_environment(&mut self) {
        self.sync = EnvironmentSync {
            revision: self.env.rev() + 1,
            env: self.env.env().clone(),
        };
    }

    /// 执行一个生物操作，把产生的增量发布给分区流并返回。
    fn run_actor_op(&mut self, op: ActorOp) -> Vec<ActorDelta> {
        let Ok(events) = run_actors(&mut self.actors, op) else {
            return Vec::new();
        };
        let changes = deltas(&self.actors, &events);
        self.streams.publish(self.actors.book(), &changes);
        changes
    }

    pub(super) fn load(&mut self, pos: ChunkPos) {
        if self.loaded.insert(pos) {
            self.run_actor_op(ActorOp::Unpark {
                region: runtime_chunk(pos),
            });
        }
    }
    pub(super) fn unload(&mut self, pos: ChunkPos) {
        self.loaded.remove(&pos);
        self.run_actor_op(ActorOp::Park {
            region: runtime_chunk(pos),
        });
        self.streams.unload(pos);
    }

    pub(super) fn tick(&mut self, dt: u64) -> Result<()> {
        let sim_ms = self
            .env
            .env()
            .sim_ms()
            .checked_add(dt)
            .context("weather clock exhausted")?;
        let clock = self
            .actors
            .clock_ms()
            .checked_add(dt)
            .context("actor clock exhausted")?;
        run_env(&mut self.env, EnvOp::Advance { until_ms: sim_ms })
            .map_err(|e| anyhow!("environment advance {e}"))?;
        self.refresh_environment();
        let loaded = self.loaded.iter().copied().map(runtime_chunk).collect();
        let moved = self.run_actor_op(ActorOp::Advance {
            until_ms: clock,
            loaded_regions: loaded,
        });
        // 离开已装载区块的生物按常驻策略停放。旧区块有移除事件，未装载目的地不可读。
        let outside: BTreeSet<_> = moved
            .iter()
            .filter_map(|d| match d {
                ActorDelta::Moved { pose, .. } => Some(wire::chunk(pose.pos_mm)),
                _ => None,
            })
            .filter(|p| !self.loaded.contains(p))
            .collect();
        for pos in outside {
            self.unload(pos);
        }
        self.tend_villagers();
        Ok(())
    }

    pub(super) fn reply(&mut self, grants: &AuthorityGrants, query: Query) -> Result<Vec<u8>> {
        let (player, _) = grants
            .authorize_any(&query.ticket)
            .context("invalid ticket")?;
        if query.body.is_empty() {
            return mw_wire::seal_environment(mw_wire::WIRE_VERSION, &self.sync)
                .map_err(|e| anyhow!("environment frame {e:?}"));
        }
        if query.body == b"V" {
            return Ok(self.village.seen_by(player.0).encode());
        }
        if query.body == b"H" {
            return self.encode_hurt_seqs(player, grants);
        }
        if query.body == b"D" {
            return Ok(self.deaths.encode_visible(|pos| {
                self.loaded.contains(&pos) && grants.subscription(player, pos).is_some()
            }));
        }
        self.streams.reply(player, &query.body, |pos| {
            grants
                .subscription(player, pos)
                .filter(|_| self.loaded.contains(&pos))
        })
    }
}
