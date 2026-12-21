//! 每刻推进工厂线：把地形快照与修订交给 [`super::factory::FactoryHost`]。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};

/// 工厂退回货物落成掉落物用的世界写者编号，不与玩家号和死亡散落（`u64::MAX`）相撞。
pub(super) const FACTORY_WRITER: u64 = u64::MAX - 1;

impl AuthorityState {
    /// 当前维度的工厂线推进；没有装配工厂时什么也不做。
    pub(super) fn step_factory(&mut self) -> Result<()> {
        if self.factory.is_none() {
            return Ok(());
        }
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        let now = self.world.now_ms();
        match self.factory.as_mut() {
            Some(f) => {
                if f.step_chests(snap, &self.chunk_revs, now, &mut self.chests.containers)? {
                    self.chests.mark_external();
                }
            }
            None => return Ok(()),
        }
        self.land_factory_drop();
        self.land_factory_looks();
        Ok(())
    }

    /// 崩溃重放用：把各维度的工厂推进到 `ms`。工厂钟只前进，早于工厂钟的时间点什么也不做。
    /// 退回的货物只留在队里不落地：崩溃前落过的掉落没进日志、已经丢了，重放结束后随现场运行落地。
    pub(super) fn replay_factory_to(&mut self, ms: u64) -> Result<()> {
        self.advance_factory_quiet(ms)?;
        for dim in self.extra_dims() {
            self.in_dim(&dim, |st| st.advance_factory_quiet(ms))??;
        }
        Ok(())
    }

    fn advance_factory_quiet(&mut self, ms: u64) -> Result<()> {
        let Some(f) = self.factory.as_mut().filter(|f| ms > f.clock_ms()) else {
            return Ok(());
        };
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        if f.step_chests(snap, &self.chunk_revs, ms, &mut self.chests.containers)? {
            self.chests.mark_external();
        }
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
        let Some(host) = self.factory.as_mut() else {
            return Ok(());
        };
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        host.bind_locks(&self.chests.containers.locks);
        host.sync_world(snap, &self.chunk_revs);
        Ok(())
    }

    /// 把一堆退回的货物作为掉落物落在原机器位置。一刻只提交一堆（同一刻的第二条会因修订过期被拒）；
    /// 掉落域满了或物品不在世界物品表里就放回队首/丢弃，前者下一刻再试。
    fn land_factory_drop(&mut self) {
        use super::death_scatter::{table_index, DROP_CAP};
        use mw_mod_drops::{DropsSnapshot, DROPS_ID};
        use mw_runtime::action::ResKey;
        use mw_runtime::RawCmd;
        let Some((at, key, count)) = self.factory.as_mut().and_then(|f| f.next_drop()) else {
            return;
        };
        let piles = self
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .map_or(usize::MAX, |(_, s)| s.drop_count);
        let Some(item) = table_index(self, &ResKey::new(key.clone(), Default::default())) else {
            eprintln!("mw-network: 工厂退回的 {key} 不在世界物品表里，已丢弃 {count} 件");
            return;
        };
        if piles >= DROP_CAP {
            if let Some(f) = self.factory.as_mut() {
                f.requeue((at, key, count));
            }
            return;
        }
        let pile = count.min(64);
        let mm = |v: i32| i64::from(v) * 1000 + 500;
        let rev = self.world.revision(DROPS_ID).unwrap_or(0);
        let sent = self.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: FACTORY_WRITER,
            op: rev + 1,
            expected_revision: rev,
            payload: format!(
                "spawn {} {} {} 0 0 0 {item} {pile} 0",
                mm(at[0]),
                mm(at[1]),
                mm(at[2])
            )
            .into_bytes(),
        });
        let rest = count - pile;
        match sent {
            Ok(_) if rest > 0 => {
                if let Some(f) = self.factory.as_mut() {
                    f.requeue((at, key, rest));
                }
            }
            Ok(_) => {}
            Err(e) => {
                eprintln!("mw-network: 工厂退回货物提交失败，下一刻重试：{e:?}");
                if let Some(f) = self.factory.as_mut() {
                    f.requeue((at, key, count));
                }
            }
        }
    }
}
