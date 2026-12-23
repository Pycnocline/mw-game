//! 挖掘、使用方块与拾取：经 `mw_actions::base::run_base` 核对，再按域提交。
//!
//! 提交顺序：先提交世界里的唯一写者（地形或掉落，一次 `World::submit`，失败时状态未变），
//! 再提交玩家表（已核对的修订不可失败），最后封存会话回执并标脏。
//! 被拒时与背包命令一致：把“未执行”封存在原操作号下，同号重放仍被拒，不会再次挖或拾。

use super::act_terrain::LocalTerrain;
use super::act_views::{stack_of, DropsSnap};
use super::command::{AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::base::{run_base, BaseStages, BaseViews};
use mw_actions::{Action, ContainerOp, Outcome, Request};
use mw_mod_containers::CONTAINERS_ID;
use mw_mod_drops::{DropsSnapshot, DROPS_ID};
use mw_mod_player::PlayerRead;
use mw_runtime::action::{Pin, Scope, ScopeKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 通过核对、等待提交的操作。
pub(super) struct Planned {
    pub(super) outcome: Outcome<BaseStages>,
    /// 回执里的目标区块。
    pub(super) chunk: ChunkPos,
}

/// 已通过票据与会话准入的挖掘、使用与拾取命令。拒绝时状态未变，结论封存为未执行。
pub(super) fn run_act(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    super::farm::plan::begin(st);
    super::husbandry::plan::begin(st);
    let broken = super::farm::plan::peek_break(st, cmd);
    let pen_broken = super::husbandry::plan::peek_break(st, cmd);
    let done = check_and_commit(st, ticket, (player, op, now, digest), cmd);
    match done {
        Ok(receipt) => {
            super::farm::plan::settle(st, broken, st.world.now_ms());
            super::husbandry::plan::settle(st, pen_broken);
            let saved = st
                .sessions
                .commit(player, op, receipt.encode().to_vec())
                .map_err(|_| anyhow!("session commit failed"));
            st.sessions.disconnected(player, now);
            saved?;
            Ok(receipt)
        }
        Err(_) => {
            let saved = st.seal_not_executed(player, op, digest, now);
            st.sessions.disconnected(player, now);
            saved?;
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

fn check_and_commit(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    if let Some(done) = super::voyage::use_block(st, ticket, who, cmd)? {
        return Ok(done);
    }
    if cmd.in_craft() {
        return super::exec_pocket::run_pocket(st, ticket, who, cmd);
    }
    let (player, op, now, _) = who;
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
            look,
            expect_chunk_rev,
        } => {
            pin_chunk(&mut expect, pos, expect_chunk_rev);
            let target = neighbor(pos, face).ok_or_else(|| anyhow!("bad face"))?;
            (
                Action::UseBlock {
                    pos,
                    face,
                    hand,
                    look,
                },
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
        AuthorityCommand::Container {
            pos,
            kind,
            slot,
            count,
            expect_rev,
        } => {
            if expect_rev != 0 {
                expect.push(Pin {
                    scope: Scope {
                        domain: CONTAINERS_ID,
                        key: ScopeKey::Block(pos),
                    },
                    rev: expect_rev,
                });
            }
            let op = ContainerOp { kind, slot, count };
            (Action::Container { pos, op }, chunk_of_cell(pos), vec![pos])
        }
        _ => bail!("not an action command"),
    };
    // 区块可编辑权：被点方块、放置位置与掉落所在区块都要有。
    for cell in &cells {
        st.grants
            .can_edit(ticket, chunk_of_cell(*cell))
            .ok_or_else(|| anyhow!("chunk access denied"))?;
        if !st.claims_allow_edit(player, *cell) {
            bail!("claim permission denied");
        }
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
            let feet = feet.map(|v| v.floor() as i32);
            let held = snap.core(player.0).and_then(|p| p.active().held());
            let held = held.map(|h| snap.registry().get(h.item).key.as_str());
            let joined = held.and_then(|h| super::line_join::of_use(snapshot, table, &action, h));
            let what = (held, joined);
            super::act_window::around(snapshot, table, &st.chunk_revs, (&cells, feet), what)
        }
    };
    let boxes = st.chests.snap_at(&cells, st.world.now_ms());
    let rules = st.place_rules();
    let views = BaseViews {
        player: &snap,
        terrain: &terrain,
        containers: &boxes,
        drops: &drops,
        gate: &rules.as_ref(),
    };
    let action = super::tool_use::resolve(&views, player, action);
    // 农耕钩子：开垦、种植与收获不是基础规则认识的放置，核对通过就直接给出计划。
    if let Action::UseBlock { pos, hand: 0, .. } = action {
        let expect_rev = match *cmd {
            AuthorityCommand::Use {
                expect_chunk_rev, ..
            } => expect_chunk_rev,
            _ => 0,
        };
        if let Some(key) = super::factory::card::check(&views, player, pos, expect_rev)? {
            return st.apply_card(who, pos, key);
        }
        if let Some(done) = super::fishing::hook(st, &views, player, pos, expect_rev)? {
            return done.finish(st, who, cmd);
        }
        let now_ms = st.world.now_ms();
        if let Some(p) = super::farm::plan::plan_use(st, &views, player, pos, expect_rev, now_ms)? {
            return super::exec_act_commit::commit(st, who, cmd, p);
        }
        if let Some(p) =
            super::husbandry::plan::plan_use(st, &views, player, pos, expect_rev, now_ms)?
        {
            return super::exec_act_commit::commit(st, who, cmd, p);
        }
    }
    let req = Request {
        player: player.0,
        op: op.0,
        now_ms: st.world.now_ms(),
        seq: op.0,
        action,
        expect,
    };
    let mut outcome = match run_base(&views, &req) {
        Ok(outcome) => outcome,
        Err(r) => {
            if let (Action::UseBlock { .. }, mw_runtime::action::Reject::Invalid(why)) =
                (action, &r)
            {
                if why.starts_with("需要先完成研究") {
                    st.notice_blocked(why);
                }
            }
            return Err(anyhow!("rejected: {r:?}"));
        }
    };
    super::exec_act_commit::may_write(st, ticket, &outcome.stages.terrain)?;
    if matches!(action, Action::UseBlock { .. }) {
        let placed: Vec<_> = outcome.stages.terrain.iter().collect();
        st.gate_charges(player, &placed)?;
        st.chests
            .create_placed(&st.block_table, &placed, &mut outcome.stages.containers)?;
    }
    super::exec_act_commit::commit(st, who, cmd, Planned { outcome, chunk })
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
