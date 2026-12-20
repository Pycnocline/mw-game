//! 挖掘、使用方块与拾取：经 `mw_actions::base::run_base` 核对，再按域提交。
//!
//! 提交顺序：先提交世界里的唯一写者（地形或掉落，一次 `World::submit`，失败时状态未变），
//! 再提交玩家表（已核对的修订不可失败），最后封存会话回执并标脏。
//! 被拒时与背包命令一致：把“未执行”封存在原操作号下，同号重放仍被拒，不会再次挖或拾。

use super::act_terrain::LocalTerrain;
use super::act_views::{stack_of, DropsSnap, NoContainers};
use super::command::{AuthorityCommand, CommandReceipt};
use super::recovery::NOT_EXECUTED;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base, BaseStages, BaseViews};
use mw_actions::{Action, Outcome, Request};
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_runtime::action::{Pin, Scope, ScopeKey, Stage};
use mw_runtime::RawCmd;
use mw_session::{OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 通过核对、等待提交的操作。
struct Planned {
    outcome: Outcome<BaseStages>,
    /// 回执里的目标区块。
    chunk: ChunkPos,
}

/// 已通过票据与会话准入的挖掘、使用与拾取命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_act(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    op: OpId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let done = plan(st, ticket, player, op, cmd, now).and_then(|p| commit(st, player, op, p));
    match done {
        Ok(receipt) => {
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(_) => {
            let saved = st.sessions.commit(player, op, NOT_EXECUTED.to_vec());
            st.sessions.disconnected(player, now);
            saved.map_err(|_| anyhow!("session commit failed"))?;
            Err(crate::RequestError::Rejected.into())
        }
    }
}

fn chunk_of_cell(pos: [i32; 3]) -> ChunkPos {
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    ChunkPos::new(x, y, z)
}

/// 面编号对应的相邻格，编号约定见 `mw_actions::base`。
fn neighbor(pos: [i32; 3], face: u8) -> Option<[i32; 3]> {
    let (axis, step) = match face {
        0 => (0, 1),
        1 => (0, -1),
        2 => (1, 1),
        3 => (1, -1),
        4 => (2, 1),
        5 => (2, -1),
        _ => return None,
    };
    let mut out = pos;
    out[axis] = out[axis].checked_add(step)?;
    Some(out)
}

fn plan(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    op: OpId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<Planned> {
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_position(player));
    let feet = mw_mod_player::PlayerRead::core(&snap, player.0)
        .map(|c| c.pose.pos)
        .ok_or_else(|| anyhow!("player missing"))?;
    let mut expect = Vec::new();
    let mut drops = DropsSnap::new(None, st.world.revision(DROPS_ID).unwrap_or(0));
    // 目标区块、请求动作与需要拷贝的方块范围。
    let (action, chunk, cells) = match *cmd {
        AuthorityCommand::Break {
            pos,
            face,
            expect_chunk_rev,
        } => {
            pin_chunk(&mut expect, pos, expect_chunk_rev);
            (Action::Break { pos, face }, chunk_of_cell(pos), vec![pos])
        }
        AuthorityCommand::Use {
            pos,
            face,
            hand,
            expect_chunk_rev,
        } => {
            pin_chunk(&mut expect, pos, expect_chunk_rev);
            let target = neighbor(pos, face).ok_or_else(|| anyhow!("bad face"))?;
            (
                Action::UseBlock { pos, face, hand },
                chunk_of_cell(pos),
                vec![pos, target],
            )
        }
        AuthorityCommand::Pickup {
            drop_id,
            expect_drop_rev,
        } => {
            if expect_drop_rev != 0 {
                expect.push(Pin {
                    scope: Scope::whole(DROPS_ID),
                    rev: expect_drop_rev,
                });
            }
            let (_, snapshot) = st
                .world
                .snapshot_of::<DropsSnapshot>(DROPS_ID)
                .ok_or_else(|| anyhow!("drops unavailable"))?;
            let view = snapshot
                .drops
                .binary_search_by_key(&drop_id, |d| d.id)
                .ok()
                .map(|i| &snapshot.drops[i])
                .ok_or_else(|| anyhow!("drop missing"))?;
            let pile = stack_of(view, &st.items, st.players.registry())
                .ok_or_else(|| anyhow!("drop item unknown"))?;
            let at = pile.pos.map(|v| v.floor() as i32);
            drops = DropsSnap::new(Some(pile), drops_rev(st));
            (Action::Pickup { drop_id }, chunk_of_cell(at), vec![at])
        }
        _ => bail!("not an action command"),
    };
    // 区块可编辑权：被点方块、放置位置与掉落所在区块都要有。
    for cell in &cells {
        st.grants
            .can_edit(ticket, chunk_of_cell(*cell))
            .ok_or_else(|| anyhow!("chunk access denied"))?;
    }
    let (snapshot, table) = (
        st.world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .ok_or_else(|| anyhow!("terrain unavailable"))?
            .1,
        &st.block_table,
    );
    let terrain = match action {
        Action::Pickup { .. } => {
            LocalTerrain::gather(snapshot, table, &st.chunk_revs, [0; 3], [-1; 3])
        }
        _ => {
            // 距脚底过远的目标直接拒绝，限制拷贝范围。
            let reach = f64::from(mw_actions::reach::block_reach()) + 3.0;
            let far = cells
                .iter()
                .any(|c| (0..3).any(|k| (f64::from(c[k]) + 0.5 - feet[k]).abs() > reach));
            if far {
                bail!("out of reach");
            }
            let lo = std::array::from_fn(|k| {
                cells
                    .iter()
                    .map(|c| c[k])
                    .min()
                    .unwrap_or(0)
                    .min(feet[k].floor() as i32)
                    - 2
            });
            let hi = std::array::from_fn(|k| {
                cells
                    .iter()
                    .map(|c| c[k])
                    .max()
                    .unwrap_or(0)
                    .max(feet[k].floor() as i32 + 3)
                    + 2
            });
            LocalTerrain::gather(snapshot, table, &st.chunk_revs, lo, hi)
        }
    };
    let boxes = NoContainers;
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
    };
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms: st.world.now_ms(),
        seq: op.0,
        action,
        expect,
    };
    let outcome = run_base(&views, &req).map_err(|r| anyhow!("rejected: {r:?}"))?;
    Ok(Planned { outcome, chunk })
}

fn drops_rev(st: &AuthorityState) -> u64 {
    st.world.revision(DROPS_ID).unwrap_or(0)
}

fn pin_chunk(expect: &mut Vec<Pin>, pos: [i32; 3], rev: u64) {
    if rev != 0 {
        expect.push(Pin {
            scope: Scope {
                domain: TERRAIN_ID,
                key: ScopeKey::Chunk(pos.map(|v| v.div_euclid(CHUNK_SIZE))),
            },
            rev,
        });
    }
}

/// 提交：世界里的唯一写者先行，失败则状态未变；之后玩家表提交不可失败。
fn commit(
    st: &mut AuthorityState,
    player: PlayerId,
    op: OpId,
    planned: Planned,
) -> Result<CommandReceipt> {
    let Planned { outcome, chunk } = planned;
    let BaseStages {
        player: player_stage,
        terrain,
        containers,
        drops,
    } = outcome.stages;
    // 宿主尚无容器状态，容器差量与“两个写者”都不可能出现，出现即拒绝。
    if !Stage::is_empty(&containers) || (!terrain.is_empty() && !Stage::is_empty(&drops)) {
        bail!("unsupported stage combination");
    }
    let (target, payload) = if !terrain.is_empty() {
        let lines = terrain
            .iter()
            .map(|(p, b)| {
                let name = st
                    .block_names
                    .get(b.0 as usize)
                    .ok_or_else(|| anyhow!("block"))?;
                Ok(format!("place {} {} {} {name}", p[0], p[1], p[2]))
            })
            .collect::<Result<Vec<_>>>()?;
        (TERRAIN_ID, lines.join("\n").into_bytes())
    } else if !Stage::is_empty(&drops) {
        (DROPS_ID, Stage::encode(&drops))
    } else {
        bail!("empty outcome");
    };
    let expected_revision = st.world.revision(target).unwrap_or(0);
    let world_receipt = st
        .world
        .submit(RawCmd {
            target: target.into(),
            player: player.0,
            op: op.0,
            expected_revision,
            payload,
        })
        .map_err(|e| anyhow!("submit failed: {e:?}"))?;
    let now = st.world.now_ms();
    st.players.commit_stage(player_stage, now);
    let touched: std::collections::BTreeSet<ChunkPos> =
        terrain.iter().map(|(p, _)| chunk_of_cell(p)).collect();
    for pos in touched {
        st.mark_chunk_dirty(pos);
    }
    let placements = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .map_or(0, |(_, t)| t.placements);
    Ok(CommandReceipt {
        chunk,
        revision: world_receipt.revision,
        placements,
    })
}
