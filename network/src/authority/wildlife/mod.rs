//! 实时服的底座生物与天气。仅模拟线程推进和存档，网络线程只递交授权请求。
mod admin;
mod client;
mod limits;
pub use limits::WildlifeLimits;
mod streams;
#[cfg(test)]
mod tests;
mod wire;

use super::{state::SimRequest, AuthorityGrants, AuthorityService};
use crate::sync::PartitionService;
use anyhow::{anyhow, ensure, Context, Result};
use mw_runtime::{
    actors_save, ActorBook, ActorDelta, ActorSpec, Handle, Registry, RegistryBuilder, Residency,
    StateStore, ACTOR_KIND,
};
use mw_save::ENVIRONMENT_DOMAIN;
use mw_wire::EnvironmentSync;
use mw_world::{
    environment::{Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS},
    ChunkPos,
};
use std::collections::{BTreeMap, BTreeSet};
use streams::{runtime_chunk, Streams};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    sync::oneshot,
};

pub use client::{WildActor, WildlifeClient, WildlifeView};
pub(super) use wire::Query;
pub(crate) const REQUEST: &[u8; 4] = b"MWE1";

pub(super) struct Wildlife {
    registry: Registry,
    specs: BTreeMap<Handle, ActorSpec>,
    book: ActorBook,
    frozen: bool,
    clock: u64,
    seed: u64,
    env: EnvironmentSync,
    weather: WeatherRegistry,
    streams: Streams,
    loaded: BTreeSet<ChunkPos>,
}

impl Wildlife {
    pub(super) fn open(
        store: &mut dyn StateStore,
        seed: i64,
        now: u64,
        positions: &BTreeSet<ChunkPos>,
        limits: WildlifeLimits,
    ) -> Result<Self> {
        let mut builder = RegistryBuilder::default();
        builder.kind(ACTOR_KIND);
        builder
            .ids(ACTOR_KIND, ["base:wanderer".into()])
            .map_err(|e| anyhow!("{e:?}"))?;
        let registry = builder.freeze().map_err(|e| anyhow!("{e:?}"))?;
        let kind = registry
            .handle(ACTOR_KIND, "base:wanderer")
            .context("actor type")?;
        let specs = BTreeMap::from([(
            kind,
            ActorSpec {
                half_width_mm: 350,
                height_mm: 1200,
                speed_mm_s: 1400,
                residency: Residency::Persistent,
            },
        )]);
        let (mut book, clock) =
            actors_save::load_from_store(store, &registry).map_err(anyhow::Error::msg)?;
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
        let outside: BTreeSet<_> = book
            .active()
            .map(|a| wire::chunk(a.pose.pos_mm))
            .filter(|p| !positions.contains(p))
            .collect();
        for pos in outside {
            book.unload_chunk(runtime_chunk(pos));
        }
        let table = registry.names(ACTOR_KIND).context("missing actor table")?;
        let mut streams = Streams::new(limits, table.names().to_vec())?;
        let initial = book
            .active()
            .copied()
            .map(ActorDelta::Spawned)
            .collect::<Vec<_>>();
        streams.publish(&book, &initial);
        let mut host = Self {
            registry,
            specs,
            book,
            frozen: false,
            clock: clock.max(now),
            seed: seed as u64,
            env: EnvironmentSync { revision: 1, env },
            weather,
            streams,
            loaded: BTreeSet::new(),
        };
        for &pos in positions {
            host.load(pos);
        }
        Ok(host)
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        actors_save::save_to_store(store, &self.registry, &self.book, self.clock)
            .map_err(anyhow::Error::msg)?;
        store.write_state(ENVIRONMENT_DOMAIN, &self.env.env.to_bytes())?;
        Ok(())
    }
    pub(super) fn load(&mut self, pos: ChunkPos) {
        if self.loaded.insert(pos) {
            let added = self.book.load_chunk(runtime_chunk(pos));
            self.streams.publish(&self.book, &added);
        }
    }
    pub(super) fn unload(&mut self, pos: ChunkPos) {
        self.loaded.remove(&pos);
        let removed = self.book.unload_chunk(runtime_chunk(pos));
        self.streams.publish(&self.book, &removed);
        self.streams.unload(pos);
    }

    pub(super) fn tick(&mut self, dt: u64) -> Result<()> {
        let clock = self
            .clock
            .checked_add(dt)
            .context("actor clock exhausted")?;
        let now = self
            .env
            .env
            .sim_ms()
            .checked_add(dt)
            .context("weather clock exhausted")?;
        self.env.revision = self
            .env
            .revision
            .checked_add(1)
            .context("environment revision exhausted")?;
        let phase = self.env.env.phase_ms();
        self.env.env.advance_to(now, self.seed, &self.weather);
        if self.frozen {
            self.env.env.set_time_of_day(phase);
        }
        let moved = self
            .book
            .step_passive(self.clock, dt, self.seed, &self.specs);
        self.clock = clock;
        self.streams.publish(&self.book, &moved);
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
        Ok(())
    }

    pub(super) fn reply(&mut self, grants: &AuthorityGrants, query: Query) -> Result<Vec<u8>> {
        let (player, _) = grants
            .authorize_any(&query.ticket)
            .context("invalid ticket")?;
        if query.body.is_empty() {
            return mw_wire::seal_environment(mw_wire::WIRE_VERSION, &self.env)
                .map_err(|e| anyhow!("environment frame {e:?}"));
        }
        self.streams.reply(player, &query.body, |pos| {
            grants
                .subscription(player, pos)
                .filter(|_| self.loaded.contains(&pos))
        })
    }
}

impl AuthorityService {
    pub(crate) async fn respond_wildlife(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let (ticket, player) = self.wildlife_ticket(reader).await?;
        let scope = crate::dimension::DimScope::read(reader).await?;
        let body = PartitionService::read_body(reader, wire::LIMIT).await?;
        ensure!(reader.read(&mut [0]).await? == 0, "trailing actor request");
        // 维度不符或代次过期的请求不进入模拟线程队列；入队后的切换由模拟线程再判一次。
        self.dims
            .admit(player, &scope)
            .map_err(|rejection| anyhow::Error::from(rejection.status()))?;
        let scope = Some(scope);
        self.wildlife_query(Query {
            ticket,
            body,
            scope,
        })
        .await
    }

    pub(crate) async fn respond_environment(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<Vec<u8>> {
        let (ticket, _) = self.wildlife_ticket(reader).await?;
        ensure!(
            reader.read(&mut [0]).await? == 0,
            "trailing environment request"
        );
        // 环境是全局的（共用一个游戏时钟），不带维度作用域。
        self.wildlife_query(Query {
            ticket,
            body: Vec::new(),
            scope: None,
        })
        .await
    }

    async fn wildlife_ticket(
        &self,
        reader: &mut (impl AsyncRead + Unpin),
    ) -> Result<([u8; 32], mw_session::PlayerId)> {
        let mut ticket = [0; 32];
        reader.read_exact(&mut ticket).await?;
        let (player, _) = self
            .grants
            .authorize_any(&ticket)
            .context("invalid ticket")?;
        Ok((ticket, player))
    }

    async fn wildlife_query(&self, query: Query) -> Result<Vec<u8>> {
        let (reply, rx) = oneshot::channel();
        self.queue.request(SimRequest::Wildlife { query, reply })?;
        rx.await.context("authority stopped")?
    }
}
