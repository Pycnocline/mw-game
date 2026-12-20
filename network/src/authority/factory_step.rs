//! 每刻推进工厂线：把地形快照与修订交给 [`super::factory::FactoryHost`]。

use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{Context, Result};

impl AuthorityState {
    /// 主维度的工厂线推进；没有装配工厂时什么也不做。
    pub(super) fn step_factory(&mut self) -> Result<()> {
        if self.factory.is_none() || !self.cur_dim.is_main() {
            return Ok(());
        }
        let snap = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("missing terrain snapshot")?
            .1;
        let now = self.world.now_ms();
        match self.factory.as_mut() {
            Some(f) => f.step(snap, &self.chunk_revs, now),
            None => Ok(()),
        }
    }
}
