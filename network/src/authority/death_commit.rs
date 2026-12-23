//! 伤害与死亡的提交：每一步先落交接日志，再提交世界里的唯一写者，最后提交玩家、容器与体征。
//!
//! 顺序与 `exec_act_commit` 一致：日志写失败则这一步什么都不改；世界提交（遗物箱的地形，或散落的掉落）
//! 失败则写作废标记，状态未变；其后玩家、容器、体征的提交对已核对的修订不可失败。
//! 第一步带体征写入与会话回执，失败整次拒绝、没有任何状态改变；之后只有散落时才有的后续步
//! （每种物品一步）失败只停下，没散的留在身上。回执字节由调用方在提交前给出，写进第一步的日志，
//! 重放后与崩溃前一致。

use super::death_query::DeathNotice;
use super::death_scatter::DEATH_WRITER;
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::TERRAIN_ID;
use anyhow::{anyhow, bail, Context, Result};
use mw_journal::Handoff;
use mw_mod_containers::ContainersStage;
use mw_mod_diet::DietStage;
use mw_mod_drops::DROPS_ID;
use mw_mod_player::PlayerStage;
use mw_mod_vitals::{DamageSource, VitalsStage};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, ChunkPos};

/// 一次伤害推演的结果，等待提交：按序的若干步，第一步含体征写入。
#[derive(Default)]
pub(super) struct HurtPlan {
    pub(super) steps: Vec<Step>,
    pub(super) notice: Option<DeathNotice>,
    pub(super) died: bool,
}

impl HurtPlan {
    /// 没有任何写入（创造模式免伤等）。
    pub(super) fn is_empty(&self) -> bool {
        self.steps.is_empty()
    }
}

/// 一次可单独落日志、单独提交的写入。
pub(super) struct Step {
    pub(super) player: PlayerStage,
    /// 体征差量与随之生效的死亡通知，只有第一步有。
    pub(super) vitals: Option<(VitalsStage, Option<DeathNotice>)>,
    /// 饮食差量，只有体征推进的第一步有。
    pub(super) diet: Option<DietStage>,
    /// 遗物箱的地形写入。
    pub(super) terrain: Vec<([i32; 3], BlockId)>,
    /// 掉落域的文本命令（散落一种物品）。
    pub(super) drops: Option<Vec<u8>>,
    pub(super) containers: ContainersStage,
    pub(super) handoff: Handoff,
}

impl Default for Step {
    fn default() -> Self {
        Self {
            player: PlayerStage::default(),
            vitals: None,
            diet: None,
            terrain: Vec::new(),
            drops: None,
            containers: ContainersStage::default(),
            handoff: Handoff::None,
        }
    }
}

/// 一次伤害的可观察结论，供调用方（命令、生物、坠落）使用。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hurt {
    /// 没有生效（创造模式免伤）。
    Ignored,
    /// 受伤但活着。
    Survived,
    /// 死亡并已办完遗物，附通知。
    Died(DeathNotice),
}

impl AuthorityState {
    /// 提交一份伤害计划。`who` 是日志记录的归属：玩家为受伤的玩家，`receipt` 空表示没有会话回执要重建。
    pub(super) fn commit_hurt(
        &mut self,
        plan: HurtPlan,
        who: (PlayerId, OpId, u64, Digest),
        ledger: Ledger,
        receipt: &[u8],
    ) -> Result<Hurt> {
        let (notice, died) = (plan.notice, plan.died);
        let death_at = self.player_position(who.0);
        for (i, step) in plan.steps.into_iter().enumerate() {
            let done = self.commit_step(step, who, ledger, if i == 0 { receipt } else { &[] });
            match done {
                Ok(()) => {}
                Err(e) if i == 0 => return Err(e),
                // 后续步失败：已办完的不回滚，没散的物品留在身上，一件不丢。
                Err(e) => {
                    eprintln!("mw-network: death scatter stopped: {e:#}");
                    break;
                }
            }
        }
        if let (true, Some(at)) = (died, death_at) {
            let dim = self.dims.current(who.0).dim.as_str().to_owned();
            if let Some(w) = self.waypoints.as_mut() {
                w.record_death(who.0 .0, &dim, at);
            }
        }
        Ok(match notice.filter(|_| died) {
            Some(n) => Hurt::Died(n),
            None => Hurt::Survived,
        })
    }

    fn commit_step(
        &mut self,
        step: Step,
        who: (PlayerId, OpId, u64, Digest),
        ledger: Ledger,
        receipt: &[u8],
    ) -> Result<()> {
        let (player, op, now, _) = who;
        let world_write = if !step.terrain.is_empty() {
            let lines = step
                .terrain
                .iter()
                .map(|(p, b)| {
                    let name = self.block_names.get(b.0 as usize).context("block name")?;
                    Ok(format!("place {} {} {} {name}", p[0], p[1], p[2]))
                })
                .collect::<Result<Vec<_>>>()?;
            let rev = self.world.revision(TERRAIN_ID).context("terrain missing")?;
            Some((TERRAIN_ID, (0, rev + 1), lines.join("\n").into_bytes()))
        } else if let Some(cmd) = step.drops {
            let rev = self.world.revision(DROPS_ID).context("drops missing")?;
            Some((DROPS_ID, (DEATH_WRITER, rev + 1), cmd))
        } else {
            None
        };
        let mut parts = Vec::new();
        parts.extend(self.player_part(player, &step.player));
        if let Some((stage, notice)) = &step.vitals {
            parts.push(self.vitals.part(player.0, stage, *notice));
        }
        parts.extend(
            step.diet
                .iter()
                .filter_map(|d| self.diets.part(player.0, d)),
        );
        if let Some((target, writer, payload)) = &world_write {
            parts.push(self.world_part(target, *writer, payload));
        }
        parts.extend(self.chest_part(&step.containers));
        let logged = self.log_parts(ledger, who, step.handoff, parts, receipt)?;
        if let Some((target, writer, payload)) = world_write {
            let expected_revision = self.world.revision(target).unwrap_or(0);
            let sent = self.world.submit(RawCmd {
                target: target.into(),
                player: writer.0,
                op: writer.1,
                expected_revision,
                payload,
            });
            if let Err(e) = sent {
                self.void_logged(logged, player, op, now);
                bail!("submit failed: {e:?}");
            }
        }
        let at = self.world.now_ms();
        self.players.commit_stage(step.player, at);
        self.chests.commit(step.containers, at);
        if let Some((stage, notice)) = step.vitals {
            self.vitals.commit(player.0, stage, notice, at);
        }
        if let Some(stage) = step.diet {
            self.diets.commit(stage, at);
        }
        let touched: std::collections::BTreeSet<ChunkPos> = step
            .terrain
            .iter()
            .map(|(p, _)| super::command::chunk_of_block(p))
            .collect();
        for pos in touched {
            self.mark_chunk_dirty(pos);
        }
        Ok(())
    }

    /// 戴着谐盾护符时先由护盾吸收；吸收后的点数才记进日志。
    fn shield_absorb(&mut self, player: PlayerId, amount: u32, cause: DamageSource) -> u32 {
        let now = self.world.now_ms();
        let worn = self
            .players
            .state
            .core(player.0)
            .is_some_and(|core| core.active().loadout(self.players.registry()).shielded());
        if !worn || matches!(cause, DamageSource::Command | DamageSource::Void) {
            if !worn {
                self.vitals.shields.remove(&player.0);
            }
            return amount;
        }
        self.vitals
            .shields
            .entry(player.0)
            .or_default()
            .absorb(now, amount)
    }

    /// 服务端内部伤害入口，供敌怪命中（`mob_hits`）与之后的坠落调用：核对、推演并提交，死亡时一并办完遗物。
    ///
    /// 没有票据与会话回执：日志归属受伤玩家、操作号 0、回执为空，崩溃重放只还原状态。
    /// 创造模式下除 [`DamageSource::Command`] 外免伤。玩家不在场、已死亡或点数为 0 时报错，状态不变。
    pub(super) fn hurt(
        &mut self,
        player: PlayerId,
        amount: u32,
        cause: DamageSource,
    ) -> Result<Hurt> {
        let amount = self.shield_absorb(player, amount, cause);
        if amount == 0 {
            return Ok(Hurt::Ignored);
        }
        let plan = self.plan_hurt(player, amount, cause)?;
        if plan.is_empty() {
            return Ok(Hurt::Ignored);
        }
        let now = self.world.now_ms();
        self.commit_hurt(plan, (player, OpId(0), now, Digest(0)), Ledger::Server, &[])
            .map_err(|e| anyhow!("hurt failed: {e}"))
    }
}
