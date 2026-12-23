//! 服务端环境与生物的每步推进及只读查询回复；自 `mod.rs` 分离以控制单文件规模。

use super::domain::run_env;
use super::{runtime_chunk, wire, ActorOp, AuthorityGrants, Query, Wildlife};
use anyhow::{anyhow, Context, Result};
use mw_mod_actors::ActorsRead;
use mw_mod_environment::Op as EnvOp;
use mw_runtime::ActorDelta;
use mw_world::sim_range::SimRange;
use std::collections::BTreeSet;

impl Wildlife {
    /// 推进环境与全部已加载区块内的生物（无模拟距离过滤）。
    #[cfg_attr(not(test), allow(dead_code))]
    pub(in crate::authority) fn tick(&mut self, dt: u64) -> Result<()> {
        self.tick_in(dt, None)
    }

    /// 推进环境与生物；给定 `sim` 时仅推进有效模拟范围内的生物，
    /// 已加载但超距的常驻与临时生物保持可见且原地不动，不触发卸载或移除。
    pub(in crate::authority) fn tick_in(&mut self, dt: u64, sim: Option<&SimRange>) -> Result<()> {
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
        let loaded: Vec<_> = self.loaded.iter().copied().map(runtime_chunk).collect();
        let sim_regions = sim.map(|range| {
            self.loaded
                .iter()
                .copied()
                .filter(|&c| range.contains(c))
                .chain(range.forced().iter().copied())
                .map(runtime_chunk)
                .collect::<BTreeSet<_>>()
                .into_iter()
                .collect::<Vec<_>>()
        });
        let moved = self.run_actor_op(ActorOp::Advance {
            until_ms: clock,
            loaded_regions: loaded,
            sim_regions,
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

    pub(in crate::authority) fn reply(
        &mut self,
        grants: &AuthorityGrants,
        query: Query,
    ) -> Result<Vec<u8>> {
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
