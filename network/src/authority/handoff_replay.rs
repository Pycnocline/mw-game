//! 崩溃后按序重放交接日志，在开放入场之前完成。
//!
//! 对 `applied_upto` 之后的每条 `Applied` 记录，逐域比较当前修订：全部等于“提交前修订”
//! 则重做各域并把回执放回会话账本；全部等于“提交后修订”说明已含，跳过；其余情况停止
//! 并报告，服务不启动，现场保留。被 `Fault` 作废的序号与 `Sealed` 的处理见各分支。

use super::dim_switch::{ADMIT_DOMAIN, DIM_DOMAIN};
use super::exec_life::ENV_JOURNAL_DOMAIN;
use super::handoff::{split_output, HandoffLog, Ledger};
use super::handoff_rev::current_rev;
use super::state::{split_qualified, AuthorityState};
use anyhow::{anyhow, bail, Result};
use mw_journal::{Kind, Record};
use mw_mod_containers::{ContainersStage, CONTAINERS_ID};
use mw_mod_environment::EnvironmentStage;
use mw_mod_factory::FACTORY_ID;
use mw_mod_player::{PlayerDomain, PlayerStage};
use mw_runtime::{action::Stage, Domain, RawCmd};
use mw_session::{OpId, PlayerId};
use std::collections::BTreeSet;

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Replayed {
    /// 重做的记录数。
    pub(super) redone: usize,
    /// 已含而跳过的记录数。
    pub(super) skipped: usize,
    /// 重建的封存数与被作废的记录数。
    pub(super) sealed: usize,
    pub(super) voided: usize,
    /// 重放结束时工厂被推进到的游戏毫秒（日志里最晚的记录或心跳）；没有记录为 0。
    pub(super) factory_ms: u64,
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
    let mut clocks = super::drop_replay::Clocks::default();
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
                super::web_step::collect(st, rec)?;
                // 记录是在这个游戏时刻作用于工厂的：先把工厂推进到那一刻，再重做。
                st.replay_factory_to(rec.now_ms)?;
                match redo(st, rec, &mut clocks)
                    .map_err(|e| anyhow!("journal seq {}: {e}", rec.seq))?
                {
                    Status::Pending => out.redone += 1,
                    Status::Included => out.skipped += 1,
                }
            }
        }
    }
    out.factory_ms = records.iter().map(|r| r.now_ms).max().unwrap_or(0);
    st.replay_factory_to(out.factory_ms)?;
    if out.redone > 0 {
        st.settle_blast_after_replay();
        for dim in st.extra_dims() {
            st.in_dim(&dim, |st| st.settle_blast_after_replay())?;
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

fn redo(
    st: &mut AuthorityState,
    rec: &Record,
    clocks: &mut super::drop_replay::Clocks,
) -> Result<Status> {
    let (ledger, digest, logged_receipt) = split_output(&rec.output)?;
    let (mut before, mut after) = (0, 0);
    for (name, pre) in &rec.pre {
        let post = rec
            .domains
            .iter()
            .find(|d| &d.name == name)
            .map_or(*pre, |d| d.post_rev);
        super::drop_replay::before(st, rec, name, *pre, clocks)?;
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
        } else if d.name == super::wildlife::village::DOMAIN {
            st.wildlife.village = super::wildlife::village::Village::decode(&d.stage)?;
        } else if d.name == ENV_JOURNAL_DOMAIN {
            let stage = EnvironmentStage::decode(&d.stage)
                .map_err(|e| anyhow!("environment stage: {e}"))?;
            mw_mod_environment::commit(st.wildlife.environment_state_mut(), &stage);
            st.wildlife.refresh_environment();
            if st.wildlife.environment_state_mut().env().solar_offset_ms() as u64 != d.post_rev {
                bail!("domain {} redone to another offset", d.name);
            }
        } else if split_qualified(&d.name)?.0 == CONTAINERS_ID {
            let (_, dim) = split_qualified(&d.name)?;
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
        } else if split_qualified(&d.name)?.0 == super::factory::card::DOMAIN {
            super::factory::card::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else if split_qualified(&d.name)?.0 == super::area::DOMAIN {
            super::area::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else if split_qualified(&d.name)?.0 == super::circuit_chip::DOMAIN {
            super::circuit_chip::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else if split_qualified(&d.name)?.0 == super::factory::link::DOMAIN {
            super::factory::link::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else if split_qualified(&d.name)?.0 == super::factory::vault::VAULT_JOURNAL {
            super::factory::vault::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else if split_qualified(&d.name)?.0 == super::decks::DECKS_DOMAIN {
            super::decks::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else if split_qualified(&d.name)?.0 == FACTORY_ID {
            super::factory::redo(st, &d.name, &d.stage, d.post_rev)?;
        } else {
            let (domain, dim) = split_qualified(&d.name)?;
            let (head, payload) = d
                .stage
                .split_at_checked(16)
                .ok_or_else(|| anyhow!("world stage too short"))?;
            let (writer, writer_op) = (
                u64::from_le_bytes(head[..8].try_into()?),
                u64::from_le_bytes(head[8..].try_into()?),
            );
            let revision = st.in_dim(&dim, |st| {
                let payload = if domain == mw_mod_drops::DROPS_ID {
                    super::drop_replay::payload(payload)?
                } else {
                    payload
                };
                redo_world(st, domain, writer, writer_op, payload)
            })??;
            if revision != d.post_rev {
                bail!("domain {} redone to revision {revision}", d.name);
            }
        }
    }
    // 回执在写日志时就已确定，重放原样放回，所以原号重试得到崩溃前的结果。
    let sessions = match ledger {
        Ledger::Command => Some(&mut st.sessions),
        Ledger::Server => Some(&mut st.srv_sessions),
        // 网页回执归网关，已在 `recover` 里收集。
        Ledger::Web => None,
    };
    if let Some(sessions) = sessions.filter(|_| !logged_receipt.is_empty()) {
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
    let (mut cells, mut bulk) = (Vec::new(), Vec::new());
    if domain == super::terrain::TERRAIN_ID {
        bulk = super::terrain::bulk::chunks(payload).map_err(|e| anyhow!("bulk payload: {e}"))?;
        if bulk.is_empty() {
            cells = terrain_cells(payload);
        }
    }
    for pos in cells.iter().map(|(p, _)| p.chunk()).chain(bulk.clone()) {
        st.ensure_resident(pos)?;
    }
    let returned =
        if domain == mw_mod_drops::DROPS_ID && writer == super::factory_step::RETURN_WRITER {
            Some(st.check_return(payload)?)
        } else {
            None
        };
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
    if let Some(index) = returned {
        st.finish_return(index);
    }
    for pos in bulk {
        st.mark_chunk_dirty(pos);
    }
    for (pos, placed) in cells {
        st.mark_chunk_dirty(pos.chunk());
        st.track_vacuum_block([pos.x, pos.y, pos.z], placed);
    }
    Ok(done.revision)
}

/// 地形载荷里每行 `place x y z 名称` 触及的位置与是否是吸物箱。
fn terrain_cells(payload: &[u8]) -> Vec<(mw_world::BlockPos, bool)> {
    String::from_utf8_lossy(payload)
        .lines()
        .filter_map(|line| {
            let mut it = line.split_whitespace().skip(1);
            let mut c = [0i32; 3];
            for v in &mut c {
                *v = it.next()?.parse().ok()?;
            }
            Some((
                mw_world::BlockPos::new(c[0], c[1], c[2]),
                it.next()? == mw_factory_host::VACUUM_BLOCK,
            ))
        })
        .collect()
}
