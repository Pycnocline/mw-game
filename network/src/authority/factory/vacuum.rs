//! 当前维度的吸物箱。每箱每拍只发布一次掉落快照、同步一次日志。
//! 候选只提供编号；每箱重新读当前权威快照，禁止把另一只箱子已经拿走的物品再拿一次。

use crate::authority::act_terrain::LocalTerrain;
use crate::authority::act_views::{stack_of, DropsSnap};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::vacuum::{run_vacuum, VacuumRequest};
use mw_factory_host::{VacuumCandidate, VACUUM_BLOCK};
use mw_journal::Handoff;
use mw_mod_containers::{Chest, Containers, CHEST_SLOTS};
use mw_mod_drops::{DropsDomain, DropsSnapshot, DropsSystem, Plan, DROPS_ID};
use mw_runtime::action::{Domain, Stage};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;

const WRITER: u64 = crate::authority::writers::VACUUM;

fn full(chest: &Chest) -> bool {
    chest
        .slots()
        .iter()
        .all(|slot| slot.is_some_and(|s| s.count >= chest.items().max_stack(s.item)))
}

impl AuthorityState {
    /// 同一刻原位拆换可能在区块镜像里看不到差异。每次地形提交后按顺序重置名单和拍期。
    pub(in crate::authority) fn track_vacuum_block(&mut self, pos: [i32; 3], placed: bool) {
        if let Some(host) = self.factory.as_mut() {
            if placed {
                let dt = self.world.now_ms().saturating_sub(host.last_ms);
                let now = host.state.industry.now_ms().saturating_add(dt);
                host.state.vacuum.place(pos, now);
            } else {
                host.state.vacuum.remove(pos);
            }
        }
    }

    /// 推进掉落碰撞场与附着空间解析器，确保与权威地形和舱体姿态同拍。
    pub(in crate::authority) fn sync_drop_fields(&self) {
        if let Some((rev, terrain)) = self.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) {
            self.drop_field.sync(rev, terrain);
        }
        if let Some((_, drops)) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID) {
            self.space_drops.sync(
                self.cur_dim.as_str(),
                &self.decks,
                &self.block_table,
                self.world.now_ms(),
                drops.locs.values().cloned(),
            );
        }
    }

    /// 世界正常按固定刻调度。拍期夹在两刻之间时，先到拍期并只补掉落物理，
    /// 再推进到本刻末尾。这样 200ms 的世界刻也能在 500ms 使用准确的堆位置和冷却。
    pub(in crate::authority) fn step_world(&mut self) -> Result<()> {
        self.sync_drop_fields();
        self.sync_drop_sim_gate();
        let start = self.world.now_ms();
        let end = start
            .checked_add(u64::from(self.world.tick_ms()))
            .context("clock overflow")?;
        while let Some(at) = self
            .factory
            .as_ref()
            .and_then(|h| h.next_world_pulse())
            .filter(|&ms| ms < end)
        {
            if self
                .world
                .snapshot_of::<DropsSnapshot>(DROPS_ID)
                .is_none_or(|(_, s)| s.drops.is_empty())
            {
                break;
            }
            self.world
                .advance(at.saturating_sub(self.world.now_ms()))
                .map_err(|e| anyhow!("authority step {e:?}"))?;
            DropsSystem::sample_now(&mut self.world).map_err(|e| anyhow!("drops sample {e:?}"))?;
            self.step_factory_slice()?;
        }
        self.world
            .advance(end - self.world.now_ms())
            .map_err(|e| anyhow!("authority step {e:?}"))?;
        self.step_dwell(end - start);
        self.evacuate_departed_drops()?;
        Ok(())
    }

    pub(in crate::authority) fn step_vacuum(&mut self) -> Result<()> {
        let Some(host) = self.factory.as_mut() else {
            return Ok(());
        };
        let now = host.state.industry.now_ms();
        let site = &mut host.state.vacuum;
        if site.next_due_ms().is_none_or(|ms| ms > now) {
            return Ok(());
        }
        let Some((_, snap)) = self.world.snapshot_of::<DropsSnapshot>(DROPS_ID) else {
            site.skip_to(now);
            return Ok(());
        };
        let dim = self.cur_dim.as_str();
        // 普通世界吸物箱只候选本维度外层空间掉落，严禁跨维度或跨空间吸入物品。
        let requests = site.candidates(
            now,
            snap.drops
                .iter()
                .filter(|d| {
                    let loc = snap.location_of(d.id);
                    loc.space.is_none() && loc.dim == dim
                })
                .map(|d| (d.id, d.pos)),
        );
        for group in requests.chunk_by(|a, b| a.chest == b.chest && a.now_ms == b.now_ms) {
            let stages = self.plan_vacuum(group)?;
            if !stages.drops.is_empty() {
                self.commit_vacuum(stages)?;
            }
        }
        Ok(())
    }

    /// 只复制目标箱。每笔通过守卫、名单、容量及两域守恒核对后才覆盖草稿。
    /// 最终容器差量是最后一笔的绝对内容，掉落差量累计每堆的绝对余量。
    fn plan_vacuum(&self, group: &[VacuumCandidate]) -> Result<BaseStages> {
        let mut accepted = BaseStages::default();
        let pos = group[0].chest;
        let (_, terrain) = self
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .context("terrain")?;
        let p = BlockPos::new(pos[0], pos[1], pos[2]);
        if terrain
            .chunks
            .get(&p.chunk())
            .is_none_or(|c| self.block_table.id(VACUUM_BLOCK) != Some(c.get(p.local())))
        {
            return Ok(accepted);
        }
        let (rev, snap) = self
            .world
            .snapshot_of::<DropsSnapshot>(DROPS_ID)
            .context("drops")?;
        let (existing, items) = self.chests.lookup(pos);
        if existing.is_some_and(|c| c.is_furnace() || full(c)) {
            return Ok(accepted);
        }
        let player = self.players.snap(PlayerId(WRITER), None);
        let terrain = LocalTerrain::gather(
            terrain,
            &self.block_table,
            &self.chunk_revs,
            [0; 3],
            [-1; 3],
        );
        // 旧档或生成的吸物箱不一定有容器记录。仅在第一笔成功吸入时一并创建。
        let mut draft = Containers::new(items.clone());
        draft.insert(
            pos,
            existing
                .cloned()
                .unwrap_or_else(|| Chest::new(CHEST_SLOTS, items.clone())),
        );
        let candidate = &group[0];
        let mut request = VacuumRequest {
            chest: pos,
            drop_id: candidate.drop_id,
            pulse: candidate.pulse,
            now_ms: candidate.now_ms,
            range: candidate.range,
            allow: candidate.allow.as_deref().map(<[_]>::to_vec),
            expect: Vec::new(),
        };
        for (index, candidate) in group.iter().enumerate() {
            let id = candidate.drop_id;
            let Ok(i) = snap.drops.binary_search_by_key(&id, |d| d.id) else {
                continue;
            };
            let Some(pile) = stack_of(&snap.drops[i], &self.items, items) else {
                continue;
            };
            let (count, key) = (pile.count, pile.key.clone());
            let drops = DropsSnap::new(Some(pile), rev);
            let views = BaseViews {
                player: &player,
                terrain: &terrain,
                containers: &draft,
                drops: &drops,
                gate: &mw_runtime::action::OpenGate,
            };
            request.drop_id = id;
            let Ok(done) = run_vacuum(&views, &request) else {
                continue;
            };
            let left = done.stages.drops.remaining_of(id).context("vacuum take")?;
            let plan = Plan::Take {
                id,
                key,
                count: count - left,
            };
            DropsDomain::apply(&drops, &mut accepted.drops, &plan)
                .map_err(|r| anyhow!("vacuum batch {r:?}"))?;
            accepted.containers = done.stages.containers;
            if index + 1 < group.len() {
                mw_mod_containers::commit(
                    &mut draft,
                    accepted.containers.clone(),
                    candidate.now_ms,
                );
                if draft.get(pos).is_some_and(full) {
                    break;
                }
            }
        }
        Ok(accepted)
    }

    /// 世界拥有掉落域，容器由服务端持有。先落两域日志，世界写者成功后容器提交不可失败。
    fn commit_vacuum(&mut self, stages: BaseStages) -> Result<()> {
        // 有些堆在两次场景发布之间生成又被吸走。此时只推进在线列表携带的修订，
        // 使打开窗口的客户端能刷新内容，无需重编码或重发未改变的整个区块。
        let next_revision = self
            .next_scene_rev
            .checked_add(1)
            .context("scene revision overflow")?;
        let rev = self.world.revision(DROPS_ID).context("drops")?;
        let now = self.world.now_ms();
        let who = (PlayerId(WRITER), OpId(rev + 1), now, Digest(0));
        let payload = stages.drops.encode();
        let parts = vec![
            self.world_part(DROPS_ID, (WRITER, rev + 1), &payload),
            self.chest_part(&stages.containers).context("vacuum box")?,
        ];
        let logged = self.log_parts(Ledger::Server, who, Handoff::Pickup, parts, &[])?;
        if let Err(e) = self.world.submit(RawCmd {
            target: DROPS_ID.into(),
            player: WRITER,
            op: rev + 1,
            expected_revision: rev,
            payload,
        }) {
            self.void_logged(logged, who.0, who.1, now);
            return Err(anyhow!("vacuum commit: {e:?}"));
        }
        self.chests.commit(stages.containers, now);
        self.next_scene_rev = next_revision;
        Ok(())
    }
}

impl super::FactoryHost {
    /// 单机转服时，工业钟可能比服务端世界钟多走了若干小时。存档按工业钟记录拍期，
    /// 将剩余时间加到工厂上次对应的世界时刻，重放领先时仍等世界追上才继续。
    pub(super) fn next_world_pulse(&self) -> Option<u64> {
        let due = self.state.vacuum.next_due_ms()?;
        let remaining = due.saturating_sub(self.state.industry.now_ms());
        self.last_ms.checked_add(remaining)
    }

    /// 重放时只消费拍期，实际吸取由交接日志重做。
    pub(in crate::authority) fn replay_pulses(&mut self) {
        self.state.vacuum.skip_to(self.state.industry.now_ms());
    }
}
