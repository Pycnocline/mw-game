//! 每刻推进工厂线：把地形快照与修订交给 [`super::factory::FactoryHost`]。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};
use mw_worldgen::water_tone::precipitation_at;
use std::sync::Arc;

/// 工厂外观写入地形的世界写者编号。
pub(super) const FACTORY_WRITER: u64 = crate::authority::writers::FACTORY;
/// 世界账本按写者与操作号去重。退货按掉落域修订编号，不能与按地形修订编号的外观共用写者。
pub(super) const RETURN_WRITER: u64 = crate::authority::writers::RETURNS;

impl AuthorityState {
    /// 当前维度的工厂线推进；没有装配工厂时什么也不做。
    pub(super) fn step_factory(&mut self) -> Result<()> {
        if self.factory.is_none() {
            return Ok(());
        }
        self.step_factory_slice()?;
        self.sync_current()?;
        self.sync_forge_decks();
        self.land_factory_drop()?;
        self.land_factory_looks();
        Ok(())
    }

    /// 跨拍时也先推进物流和箱子修订，与重放顺序一致。退货和外观仍只在世界刻末提交。
    pub(super) fn step_factory_slice(&mut self) -> Result<()> {
        self.sync_aboard()?;
        self.catch_up_port_furnaces(self.world.now_ms());
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        let now = self.world.now_ms();
        let weather = mw_world::environment::WeatherRegistry::new();
        let raining = self.wildlife.environment().view(&weather).precipitation >= 50;
        let (seed, main) = (self.wildlife.seed() as i64, self.cur_dim.is_main());
        match self.factory.as_mut() {
            Some(f) => {
                let at = move |p: mw_world::BlockPos| {
                    if !main {
                        return mw_world::Precipitation::Rain;
                    }
                    let kind = precipitation_at(seed, p.x.into(), p.z.into());
                    kind.at_height(p.y)
                };
                f.report_weather(raining, Arc::new(at));
                for pos in f.furnaces_to_catch_up() {
                    self.chests.catch_up(pos, now);
                }
                if f.step_chests(snap, &self.chunk_revs, now, &mut self.chests.containers)? {
                    self.chests.mark_external();
                }
            }
            None => return Ok(()),
        }
        self.keep_adrift();
        self.step_vacuum()
    }

    /// 崩溃重放用：把各维度的工厂推进到 `ms`。工厂钟只前进，早于工厂钟的时间点什么也不做。
    /// 推进只重建退货队列。实际落地由日志重做，旧日志未落地的货物随现场运行继续提交。
    pub(super) fn replay_factory_to(&mut self, ms: u64) -> Result<()> {
        self.advance_factory_quiet(ms)?;
        for dim in self.extra_dims() {
            self.in_dim(&dim, |st| st.advance_factory_quiet(ms))??;
        }
        Ok(())
    }

    /// 库网口挨着的熔炉补算到 `ms`，口搬走和送进的东西才按现在的燃烧状态算。
    fn catch_up_port_furnaces(&mut self, ms: u64) {
        let near = self.factory.as_mut().map(|f| f.vault_port_neighbors());
        for pos in near.into_iter().flatten() {
            self.chests.catch_up(pos, ms);
        }
    }

    fn advance_factory_quiet(&mut self, ms: u64) -> Result<()> {
        self.catch_up_port_furnaces(ms);
        if self.factory.as_ref().is_none_or(|f| ms <= f.clock_ms()) {
            return Ok(());
        }
        self.sync_aboard()?;
        let Some(f) = self.factory.as_mut() else {
            return Ok(());
        };
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        for pos in f.furnaces_to_catch_up() {
            self.chests.catch_up(pos, ms);
        }
        let changed = f.step_chests(snap, &self.chunk_revs, ms, &mut self.chests.containers)?;
        f.replay_pulses();
        if changed {
            self.chests.mark_external();
        }
        self.keep_adrift();
        Ok(())
    }

    /// 有工厂线时按游戏时间追加心跳，让崩溃重放知道工厂至少推进到了哪里。没有交接日志什么也不做。
    pub(super) fn beat_journal(&mut self) -> Result<()> {
        if self.factory.is_none() {
            return Ok(());
        }
        let now = self.world.now_ms();
        match self.handoff.as_mut() {
            Some(log) => log.beat(now),
            None => Ok(()),
        }
    }

    /// 开服后把存档里记着的含工厂方块的区块登记为常驻，再同步镜像。区块读不出来只记一行，不挡开服。
    /// 区块很多时分批同步，免得登记途中被淘汰的区块没来得及进镜像。
    pub(super) fn resume_factory_chunks(&mut self) -> Result<usize> {
        let Some(list) = self.factory.as_mut().map(|f| f.take_resume()) else {
            return Ok(0);
        };
        let started = std::time::Instant::now();
        let mut failed = None;
        let loaded = self.ensure_resident_many(&list, |st, done| {
            if done % 256 == 0 {
                if let Err(e) = st.sync_factory() {
                    failed.get_or_insert(e);
                }
            }
        })?;
        if let Some(e) = failed {
            return Err(e);
        }
        self.sync_factory()?;
        if !list.is_empty() {
            eprintln!(
                "mw-network: 工厂区块 {loaded}/{} 个已登记为常驻，用时 {:?}",
                list.len(),
                started.elapsed()
            );
        }
        Ok(loaded)
    }

    /// 按当前世界同步当前维度的工厂镜像，不推进时间。崩溃重放工厂记录之前调用：
    /// 机器要先登记，差量才落得下。没有工厂线什么也不做。
    pub(super) fn sync_factory(&mut self) -> Result<()> {
        self.sync_factory_ground()?;
        self.sync_aboard()
    }

    /// 同上，只看地形。载具上的方块正改到一半时用。
    pub(super) fn sync_factory_ground(&mut self) -> Result<()> {
        let Some(host) = self.factory.as_mut() else {
            return Ok(());
        };
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        host.bind_locks(&self.chests.containers.locks);
        if host.sync_world_with(snap, &self.chunk_revs, &mut self.chests.containers) {
            self.chests.mark_external();
        }
        self.keep_adrift();
        Ok(())
    }
}
