//! 右键状态方块（开合、电路导线、裂纹表面，以及手持火把点燃炸药）：规则在 `mw-mod-blocks::interact`，这里只给权威条件。
//!
//! 钥匙看创造模式，镐看服务端手持，门洞受阻看在线玩家的身体；客户端什么都不预测。
//! 改动按地形命令先落交接日志再提交；回执是地形修订加一与累计放置数。

use super::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_items::ToolKind;
use mw_journal::Handoff;
use mw_mod_blast::{CHARGE_LIT_BLOCK, HAND_FUSE_MS};
use mw_mod_blocks::{interact, refusal, utility::DESK_BELL, InteractCtx, UseCtx};
use mw_mod_player::{Mode, PlayerRead};
use mw_runtime::RawCmd;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::BlockPos;

/// 站立与蹲姿眼高和身体尺寸，与单机玩家配置一致。
const EYE_HEIGHT: f64 = 1.62;
const CROUCH_EYE_HEIGHT: f64 = 1.27;
const HALF_WIDTH: f32 = 0.3;
const HEIGHT: f32 = 1.8;

pub(super) fn run_interact(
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

/// 站在 `feet` 的玩家够不够得着 `pos`，`bonus` 是饰品加长的距离。
pub(super) fn reaches(feet: [f64; 3], crouching: bool, pos: [i32; 3], bonus: u32) -> bool {
    let eye_h = if crouching {
        CROUCH_EYE_HEIGHT
    } else {
        EYE_HEIGHT
    };
    let eye = [feet[0], feet[1] + eye_h, feet[2]];
    let dist = (0..3)
        .map(|k| (f64::from(pos[k]) + 0.5 - eye[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    dist <= f64::from(mw_actions::reach::block_reach()) + f64::from(bonus) + 1.0
}

/// 身体与 `cell` 相交的在线玩家数。
pub(super) fn inside(players: &[(PlayerId, [f32; 3])], cell: BlockPos) -> usize {
    let c = [cell.x, cell.y, cell.z].map(|v| v as f32);
    players
        .iter()
        .filter(|(_, f)| {
            f[0] + HALF_WIDTH > c[0]
                && f[0] - HALF_WIDTH < c[0] + 1.0
                && f[1] + HEIGHT > c[1]
                && f[1] < c[1] + 1.0
                && f[2] + HALF_WIDTH > c[2]
                && f[2] - HALF_WIDTH < c[2] + 1.0
        })
        .count()
}

fn commit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, op, now, _) = who;
    let AuthorityCommand::Interact { pos } = *cmd else {
        bail!("not an interact command");
    };
    st.ensure_player(player, ticket, now)?;
    let at = BlockPos::new(pos[0], pos[1], pos[2]);
    let snap = st.players.snap_pose(player, st.player_pose(player));
    let core = snap.core(player.0).context("player missing")?;
    let feet = core.pose.pos;
    let creative = core.mode == Mode::Creative;
    let has_pickaxe = creative
        || core.active().held().is_some_and(|s| {
            let tool = snap.registry().get(s.item).tool;
            tool.is_some_and(|t| t.kind == ToolKind::Pickaxe)
        });
    let torch = core
        .active()
        .held()
        .is_some_and(|s| snap.registry().get(s.item).key.starts_with("torch"));
    let denied = st.blast_denied(player);
    let bonus = core.active().loadout(snap.registry()).reach_bonus();
    ensure!(
        reaches(feet, snap.crouching(player.0), pos, bonus),
        "out of reach"
    );
    // 别人看上报位姿；自己用同一份权威位姿（没上报过也算在场）。
    let mut players = st.online_positions();
    players.retain(|(id, _)| *id != player);
    players.push((player, feet.map(|v| v as f32)));
    let ctx = InteractCtx {
        open: UseCtx {
            has_key: creative,
            signal: false,
            inside: inside(&players, at),
        },
        has_pickaxe,
    };
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    let names = &st.block_names;
    let name_at = |p: BlockPos| {
        let id = terrain.chunks.get(&p.chunk())?.get(p.local());
        names.get(id.0 as usize).cloned()
    };
    if name_at(at).is_some_and(|n| n.strip_prefix("base:") == Some(DESK_BELL)) {
        // 不改世界，回执沿用现有修订。
        let receipt = CommandReceipt {
            chunk: chunk_of_block(&pos),
            revision: st.world.revision(TERRAIN_ID).unwrap_or(0),
            placements: terrain.placements,
        };
        super::bell::ring(st, player, pos)?;
        return Ok(receipt);
    }
    let circuit = name_at(at)
        .and_then(|n| mw_circuit::Piece::parse(&n))
        .and_then(mw_circuit::activate);
    let charge = name_at(at).filter(|n| st.unlit_charge(pos, n)).is_some();
    let writes = if charge {
        ensure!(torch, "needs a torch");
        if let Some(why) = denied {
            bail!("rejected: {why}");
        }
        vec![(at, CHARGE_LIT_BLOCK.to_owned())]
    } else if let Some(next) = circuit {
        vec![(at, next.name())]
    } else {
        match interact(&name_at, at, ctx) {
            Some(writes) => writes,
            None => {
                // 通用回执只说“没执行”，原因单独告诉本人。
                if let Some(why) = name_at(at).and_then(|n| refusal(&n, ctx)) {
                    st.chat.tell(player, why.into())?;
                }
                bail!("nothing to do");
            }
        }
    };
    let placed = terrain.placements;
    let mut lines = Vec::with_capacity(writes.len());
    let mut touched = Vec::with_capacity(writes.len());
    for (p, name) in &writes {
        let cell = [p.x, p.y, p.z];
        let chunk = chunk_of_block(&cell);
        st.grants
            .can_edit(ticket, chunk)
            .ok_or_else(|| anyhow!("chunk access denied"))?;
        ensure!(
            st.claims_allow_edit(player, cell),
            "claim permission denied"
        );
        ensure!(st.block_names.contains(name), "block state not in world");
        lines.push(format!("place {} {} {} {name}", p.x, p.y, p.z));
        touched.push(chunk);
    }
    let expected = CommandReceipt {
        chunk: chunk_of_block(&pos),
        revision: st.world.revision(TERRAIN_ID).unwrap_or(0) + 1,
        placements: placed + lines.len() as u64,
    };
    let payload = lines.join("\n").into_bytes();
    let part = st.world_part(TERRAIN_ID, (player.0, op.0), &payload);
    let logged = st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        vec![part],
        &expected.encode(),
    )?;
    let expected_revision = st.world.revision(TERRAIN_ID).unwrap_or(0);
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
    for chunk in touched {
        st.mark_chunk_dirty(chunk);
    }
    if charge {
        st.ignite_charges(player, &[pos], HAND_FUSE_MS)?;
    }
    Ok(expected)
}
