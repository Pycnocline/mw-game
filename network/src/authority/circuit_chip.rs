//! 联机给信号芯片装内容：核对够得着、改得动、看得见，写交接日志，再装进电路。规则在 `mw-circuit`。
//!
//! 日志里记的是抄好的图纸，不是框：重放时框里的方块可能已经变了。电路状态自己随存档点提交，
//! 存档点之后装的芯片靠这份日志找回来。装好的方块写在同一条记录里，内容在不在以方块为准。

use super::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use super::command_codec::{put_pos, read_pos};
use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::state::{qualify, split_qualified, AuthorityState};
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_circuit::{Cell, ChipSource, SHEET_SIDE};
use mw_journal::Handoff;
use mw_mod_player::PlayerRead;
use mw_runtime::RawCmd;
use mw_save::StateStore;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::ChunkPos;
use std::collections::BTreeSet;

/// 日志域名，也是修订的存档域名。
pub(super) const DOMAIN: &str = "authority-circuit-chip";
/// 命令编号，见 `command_codec`。
const TAG: u8 = 23;
const AREA: u8 = 0;
const COPY: u8 = 1;

/// 一个维度装过多少次芯片，跨重启稳定。
#[derive(Default)]
pub(super) struct ChipLog {
    rev: u64,
}

impl ChipLog {
    pub(super) fn open(store: &mut dyn StateStore) -> Result<Self> {
        let Some(bytes) = store.read_state(DOMAIN)? else {
            return Ok(Self::default());
        };
        let rev = bytes.as_slice().try_into();
        let rev = rev.map_err(|_| anyhow!("{DOMAIN} 存档域长度不是 8 字节"))?;
        Ok(Self {
            rev: u64::from_le_bytes(rev),
        })
    }

    pub(super) fn save(&self, store: &mut dyn StateStore) -> Result<()> {
        // 没装过芯片的维度不多写一个域。
        if self.rev > 0 {
            store.write_state(DOMAIN, &self.rev.to_le_bytes())?;
        }
        Ok(())
    }
}

pub(super) fn encode_command(pos: &Cell, from: &ChipSource) -> Vec<u8> {
    let mut out = vec![TAG];
    put_pos(&mut out, pos);
    match from {
        ChipSource::Area(a, b) => {
            out.push(AREA);
            put_pos(&mut out, a);
            put_pos(&mut out, b);
        }
        ChipSource::Copy(other) => {
            out.push(COPY);
            put_pos(&mut out, other);
        }
    }
    out
}

pub(super) fn decode_command(input: &[u8]) -> Result<AuthorityCommand> {
    ensure!(input.len() > 12, "truncated chip command");
    let (pos, rest) = (read_pos(&input[..12])?, &input[13..]);
    let from = match (input[12], rest.len()) {
        (AREA, 24) => ChipSource::Area(read_pos(&rest[..12])?, read_pos(&rest[12..])?),
        (COPY, 12) => ChipSource::Copy(read_pos(rest)?),
        _ => bail!("bad chip command"),
    };
    Ok(AuthorityCommand::Chip { pos, from })
}

/// 要读到的区块。框太大时返回空，由规则去拒绝。
fn chunks(from: &ChipSource) -> BTreeSet<ChunkPos> {
    let (a, b) = match from {
        ChipSource::Area(a, b) => (*a, *b),
        ChipSource::Copy(c) => (*c, *c),
    };
    if (0..3).any(|k| a[k].abs_diff(b[k]) >= SHEET_SIDE as u32) {
        return BTreeSet::new();
    }
    let (a, b) = (chunk_of_block(&a), chunk_of_block(&b));
    let span = |p: i32, q: i32| p.min(q)..=p.max(q);
    span(a.x, b.x)
        .flat_map(|x| span(a.y, b.y).map(move |y| (x, y)))
        .flat_map(|(x, y)| span(a.z, b.z).map(move |z| ChunkPos::new(x, y, z)))
        .collect()
}

pub(super) fn run_chip(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = commit(st, ticket, (player, op, now, digest), cmd);
    super::exec_life::settle(st, who, now, done)
}

fn commit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let AuthorityCommand::Chip { pos, from } = cmd else {
        bail!("not a chip command");
    };
    let (player, op, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap_pose(player, st.player_pose(player));
    let core = snap.core(player.0).context("player missing")?;
    let bonus = core.active().loadout(snap.registry()).reach_bonus();
    ensure!(
        super::exec_blocks::reaches(core.pose.pos, snap.crouching(player.0), *pos, bonus),
        "out of reach"
    );
    let chunk = chunk_of_block(pos);
    ensure!(
        st.grants.can_edit(ticket, chunk).is_some(),
        "chunk access denied"
    );
    for at in chunks(from) {
        ensure!(
            st.grants.authorize(ticket, at).is_some(),
            "source not visible"
        );
        st.ensure_resident(at)?;
    }
    st.observe_circuit();
    let site = st.circuit.site_mut();
    let sheet = site.draft(*pos, *from)?;
    let name = site.filled(*pos).context("not a chip")?.name();
    ensure!(st.block_names.contains(&name), "block state not in world");
    let payload = format!("place {} {} {} {name}", pos[0], pos[1], pos[2]).into_bytes();
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    let receipt = CommandReceipt {
        chunk,
        revision: expected_revision + 1,
        placements: terrain.placements + 1,
    };
    let block = st.world_part(TERRAIN_ID, (player.0, op.0), &payload);
    let rev = st.circuit.chips.rev;
    let mut stage = Vec::new();
    put_pos(&mut stage, pos);
    stage.extend_from_slice(&sheet);
    let part = Part {
        name: qualify(DOMAIN, &st.cur_dim),
        pre: rev,
        post: rev + 1,
        stage,
    };
    let receipt_bytes = receipt.encode();
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        vec![block, part],
        &receipt_bytes,
    )?;
    let sent = st.world.submit(RawCmd {
        target: TERRAIN_ID.into(),
        player: player.0,
        op: op.0,
        expected_revision,
        payload,
    });
    if let Err(e) = sent {
        st.void_logged(logged, player, op, now);
        bail!("submit failed: {e:?}");
    }
    st.mark_chunk_dirty(chunk);
    // 图纸刚按同一片芯片抄好，这里不会失败；修订照样要跟上日志。
    st.circuit.chips.rev = rev + 1;
    st.circuit.site_mut().program(*pos, &sheet)?;
    Ok(receipt)
}

/// 重放用：某个域名（可带 `@维度`）的当前修订。
pub(super) fn current_rev(st: &mut AuthorityState, name: &str) -> Result<u64> {
    let (_, dim) = split_qualified(name)?;
    st.in_dim(&dim, |st| st.circuit.chips.rev)
}

/// 重放用：把日志里的图纸再装一次。
pub(super) fn redo(st: &mut AuthorityState, name: &str, stage: &[u8], post: u64) -> Result<()> {
    let (_, dim) = split_qualified(name)?;
    let (pos, sheet) = stage.split_at_checked(12).context("chip stage too short")?;
    let pos = read_pos(pos)?;
    st.in_dim(&dim, |st| {
        ensure!(st.circuit.chips.rev + 1 == post, "circuit chip replay");
        st.ensure_resident(chunk_of_block(&pos))?;
        st.observe_circuit();
        if let Err(e) = st.circuit.site_mut().program(pos, sheet) {
            // 一片芯片装不回去不值得拒绝开服，玩家可以重装。
            eprintln!("重放信号芯片 {pos:?} 失败：{e}");
        }
        st.circuit.chips.rev = post;
        Ok(())
    })?
}
