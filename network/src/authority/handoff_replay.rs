//! 崩溃后按序重放交接日志，在开放入场之前完成。
//!
//! 对 `applied_upto` 之后的每条 `Applied` 记录，逐域比较当前修订：全部等于“提交前修订”
//! 则重做各域并把回执放回会话账本；全部等于“提交后修订”说明已含，跳过；其余情况停止
//! 并报告，服务不启动，现场保留。被 `Fault` 作废的序号与 `Sealed` 的处理见各分支。

use super::dim_switch::{ADMIT_DOMAIN, DIM_DOMAIN};
use super::exec_life::ENV_JOURNAL_DOMAIN;
use super::handoff::{split_output, HandoffLog, Ledger};
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Result};
use mw_journal::{Kind, Record};
use mw_mod_containers::{ContainersStage, CONTAINERS_ID};
use mw_mod_environment::EnvironmentStage;
use mw_mod_factory::FACTORY_ID;
use mw_mod_player::{PlayerDomain, PlayerStage};
use mw_runtime::action::Stage;
use mw_runtime::{Domain, RawCmd};
use mw_session::{OpId, PlayerId};
use std::collections::BTreeSet;

/// 重放结果，供启动日志与测试核对。
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Replayed {
    /// 重做的记录数。
    pub(super) redone: usize,
    /// 已含而跳过的记录数。
    pub(super) skipped: usize,
    /// 重建的封存数。
    pub(super) sealed: usize,
    /// 被作废的记录数。
    pub(super) voided: usize,
}

#[derive(PartialEq)]
enum Status {
    Pending,
    Included,
}

/// 重放 `applied_upto` 之后的全部记录。
pub(super) fn recover(st: &mut AuthorityState, applied_upto: u64) -> Result<Replayed> {
    let Some(log) = st.handoff.as_ref() else {
        return Ok(Replayed::default());
    };
    let records = read_all(log, applied_upto)?;
    let voided: BTreeSet<u64> = records
        .iter()
        .filter(|r| r.kind == Kind::Fault)
        .filter_map(|r| Some(u64::from_le_bytes(r.output.as_slice().try_into().ok()?)))
        .collect();
    let mut out = Replayed::default();
    for rec in &records {
        match rec.kind {
            Kind::Fault | Kind::Tick => {}
            _ if voided.contains(&rec.seq) => out.voided += 1,
            Kind::Sealed => {
                let (_, digest, _) = split_output(&rec.output)?;
                st.sessions.replay_commit(
                    PlayerId(rec.player),
                    OpId(rec.op),
                    digest,
                    super::recovery::NOT_EXECUTED.to_vec(),
                );
                out.sealed += 1;
            }
            Kind::Applied => {
                match redo(st, rec).map_err(|e| anyhow!("journal seq {}: {e}", rec.seq))? {
                    Status::Pending => out.redone += 1,
                    Status::Included => out.skipped += 1,
                }
            }
        }
    }
    Ok(out)
}

fn read_all(log: &HandoffLog, after: u64) -> Result<Vec<Record>> {
    log.journal()
        .scan(after)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| anyhow!("journal scan: {e}"))
}

fn current_rev(st: &mut AuthorityState, rec: &Record, name: &str) -> Result<u64> {
    if name == ADMIT_DOMAIN {
        // 已在场或分片里有记录就算已含；分片损坏则报错，不当作首次登录。
        let player = PlayerId(rec.player);
        if st.players.is_present(player) {
            return Ok(1);
        }
        return match st.load_player_shard(player)? {
            Some(shard) => {
                let spawn = st.world_spawn();
                st.admit_player(player, Some(shard), spawn, rec.now_ms);
                Ok(1)
            }
            None => Ok(0),
        };
    }
    if name == <PlayerDomain as Domain>::ID || name == DIM_DOMAIN {
        st.ensure_player_replay(PlayerId(rec.player), rec.now_ms)?;
        Ok(st.players.stable_rev(PlayerId(rec.player)))
    } else if name == super::vitals::JOURNAL_DOMAIN {
        // 体征与玩家表同时入场；崩溃前的伤害与死亡只在日志里，修订从分片起算。
        st.ensure_player_replay(PlayerId(rec.player), rec.now_ms)?;
        Ok(st.vitals.stable_rev(rec.player))
    } else if name == super::diet::JOURNAL_DOMAIN {
        st.ensure_player_replay(PlayerId(rec.player), rec.now_ms)?;
        Ok(st.diets.stable_rev(rec.player))
    } else if name == ENV_JOURNAL_DOMAIN {
        // 环境域修订不跨重启，且时间与天气的管理命令不进日志：睡觉跳夜以太阳偏移（补码）作修订，
        // 等于提交后的值算已含，其余一律当作未含而重做（绝对写入），不因环境偏离而拒绝开服。
        let cur = st.wildlife.environment_state_mut().env().solar_offset_ms() as u64;
        let pre = rec
            .pre
            .iter()
            .find(|(n, _)| n == name)
            .map_or(cur, |(_, p)| *p);
        let post = rec
            .domains
            .iter()
            .find(|d| d.name == *name)
            .map_or(cur, |d| d.post_rev);
        Ok(if cur == post { post } else { pre })
    } else if super::state::split_qualified(name)?.0 == CONTAINERS_ID {
        let (_, dim) = super::state::split_qualified(name)?;
        Ok(st.in_dim(&dim, |st| st.chests.rev())?)
    } else if super::state::split_qualified(name)?.0 == FACTORY_ID {
        super::factory::current_rev(st, name)
    } else {
        // 世界里的域（地形、掉落，以及之后注册的容器等）：修订由该维度的世界给出，
        // 额外维度的域名带 `@维度标识`。
        let (domain, dim) = super::state::split_qualified(name)?;
        st.in_dim(&dim, |st| st.world.revision(domain))?
            .ok_or_else(|| anyhow!("domain {name} is not mounted, cannot replay"))
    }
}

fn redo(st: &mut AuthorityState, rec: &Record) -> Result<Status> {
    let (ledger, digest, logged_receipt) = split_output(&rec.output)?;
    let (mut before, mut after) = (0, 0);
    for (name, pre) in &rec.pre {
        let post = rec
            .domains
            .iter()
            .find(|d| &d.name == name)
            .map_or(*pre, |d| d.post_rev);
        let now = current_rev(st, rec, name)?;
        if now == *pre && post != *pre {
            before += 1;
        } else if now == post {
            after += 1;
        } else {
            bail!("domain {name} is at revision {now}, record expects {pre} or {post}");
        }
    }
    if before != 0 && after != 0 {
        bail!("domains disagree about whether the record is included");
    }
    if after != 0 || before == 0 {
        return Ok(Status::Included);
    }
    for d in &rec.domains {
        if d.name == ADMIT_DOMAIN {
            let bits: Vec<f64> = d
                .stage
                .chunks_exact(8)
                .map(|b| Ok(f64::from_bits(u64::from_le_bytes(b.try_into()?))))
                .collect::<Result<_>>()?;
            let spawn: [f64; 3] = bits
                .try_into()
                .map_err(|_| anyhow!("admit record needs three coordinates"))?;
            st.admit_player(PlayerId(rec.player), None, spawn, rec.now_ms);
        } else if d.name == DIM_DOMAIN {
            let (dim, leave) = super::dim_switch::parse_dim_stage(&d.stage)?;
            st.players
                .change_dimension(PlayerId(rec.player), dim, leave);
        } else if d.name == <PlayerDomain as Domain>::ID {
            let stage = PlayerStage::decode(&d.stage).map_err(|e| anyhow!("player stage: {e}"))?;
            st.players
                .commit_player(PlayerId(rec.player), stage, rec.now_ms);
        } else if d.name == super::vitals::JOURNAL_DOMAIN {
            st.vitals.redo(rec.player, &d.stage, rec.now_ms)?;
            if st.vitals.stable_rev(rec.player) != d.post_rev {
                bail!("domain {} redone to revision {}", d.name, d.post_rev);
            }
        } else if d.name == super::diet::JOURNAL_DOMAIN {
            st.diets.redo(rec.player, &d.stage, rec.now_ms)?;
            if st.diets.stable_rev(rec.player) != d.post_rev {
                bail!("domain {} redone to revision {}", d.name, d.post_rev);
            }
        } else if d.name == ENV_JOURNAL_DOMAIN {
            let stage = EnvironmentStage::decode(&d.stage)
                .map_err(|e| anyhow!("environment stage: {e}"))?;
            mw_mod_environment::commit(st.wildlife.environment_state_mut(), &stage);
            st.wildlife.refresh_environment();
            if st.wildlife.environment_state_mut().env().solar_offset_ms() as u64 != d.post_rev {
                bail!("domain {} redone to another offset", d.name);
            }
        } else if super::state::split_qualified(&d.name)?.0 == CONTAINERS_ID {
            let (_, dim) = super::state::split_qualified(&d.name)?;
            let stage =
                ContainersStage::decode(&d.stage).map_err(|e| anyhow!("containers stage: {e}"))?;
            // 记录里的时间是服务运行的墙钟毫秒，不是游戏时间；重放不补算熔炉，
            // 燃烧状态从最近一次存档起算，槽位以日志里的绝对内容为准。
            let rev = st.in_dim(&dim, |st| {
                let now = st.world.now_ms();
                st.chests.commit(stage, now);
                st.chests.rev()
            })?;
            if rev != d.post_rev {
                bail!("domain {} redone to revision {rev}", d.name);
            }
        } else if super::state::split_qualified(&d.name)?.0 == FACTORY_ID {
            super::factory::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else {
            let (domain, dim) = super::state::split_qualified(&d.name)?;
            let (head, payload) = d
                .stage
                .split_at_checked(16)
                .ok_or_else(|| anyhow!("world stage too short"))?;
            let (writer, writer_op) = (
                u64::from_le_bytes(head[..8].try_into()?),
                u64::from_le_bytes(head[8..].try_into()?),
            );
            let revision = st.in_dim(&dim, |st| {
                redo_world(st, domain, writer, writer_op, payload)
            })??;
            if revision != d.post_rev {
                bail!("domain {} redone to revision {revision}", d.name);
            }
        }
    }
    // 回执在写日志时就已确定，重放原样放回，所以原号重试得到崩溃前的结果。
    if !logged_receipt.is_empty() {
        let sessions = match ledger {
            Ledger::Command => &mut st.sessions,
            Ledger::Server => &mut st.srv_sessions,
        };
        sessions.replay_commit(
            PlayerId(rec.player),
            OpId(rec.op),
            digest,
            logged_receipt.to_vec(),
        );
    }
    Ok(Status::Pending)
}

/// 在当前换进的维度世界里重做一条世界域提交；地形先补载未驻留的区块。
fn redo_world(
    st: &mut AuthorityState,
    domain: &str,
    writer: u64,
    writer_op: u64,
    payload: &[u8],
) -> Result<u64> {
    let chunks = if domain == super::terrain::TERRAIN_ID {
        terrain_chunks(payload)
    } else {
        Vec::new()
    };
    for chunk in &chunks {
        st.ensure_resident(*chunk)?;
    }
    let expected_revision = st.world.revision(domain).unwrap_or(0);
    let done = st
        .world
        .submit(RawCmd {
            target: domain.to_owned(),
            player: writer,
            op: writer_op,
            expected_revision,
            payload: payload.to_vec(),
        })
        .map_err(|e| anyhow!("redo submit: {e:?}"))?;
    for chunk in chunks {
        st.mark_chunk_dirty(chunk);
    }
    Ok(done.revision)
}

/// 地形载荷里每行 `place x y z 名称` 触及的区块。
fn terrain_chunks(payload: &[u8]) -> Vec<mw_world::ChunkPos> {
    let size = mw_world::CHUNK_SIZE;
    String::from_utf8_lossy(payload)
        .lines()
        .filter_map(|line| {
            let mut it = line.split_whitespace().skip(1);
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = it.next()?.parse::<i32>().ok()?.div_euclid(size);
            }
            Some(mw_world::ChunkPos::new(c[0], c[1], c[2]))
        })
        .collect()
}
