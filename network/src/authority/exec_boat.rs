//! 船的命令：放置扣手持的船，收回放进背包，上下船只改内存里的乘坐关系。

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{bail, ensure, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_transport::BOAT_ITEM;
use mw_world::{BlockPos, ChunkPos, CHUNK_SIZE};

/// 触达余量：玩家与船的位姿各有一刻的滞后，船身本身也有宽度。
const REACH_SLACK: f32 = 2.0;

/// 这个船底位置下面是不是水。
pub(super) fn afloat(st: &AuthorityState, feet: [f32; 3]) -> bool {
    let Some((_, terrain)) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID) else {
        return false;
    };
    [0.0, 0.5].into_iter().any(|down| {
        let c = [feet[0], feet[1] - down, feet[2]].map(|v| v.floor() as i32);
        let p = BlockPos::new(c[0], c[1], c[2]);
        terrain.chunks.get(&p.chunk()).is_some_and(|chunk| {
            st.block_names
                .get(chunk.get(p.local()).0 as usize)
                .is_some_and(|n| n.starts_with("base:water"))
        })
    })
}

pub(super) fn run_boat(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let done = apply(st, ticket, (player, op, now, digest), cmd);
    super::exec_life::settle(st, who, now, done)
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Boat { op, id, pos_mm } = *cmd else {
        bail!("not a boat command");
    };
    st.ensure_player(player, ticket, now)?;
    let feet = st.player_position(player).context("not placed yet")?;
    let at = if op == 0 {
        pos_mm
    } else {
        st.wildlife.boat_pose(id).context("no such boat")?.pos_mm
    };
    if op != 2 {
        let dist = (0..3)
            .map(|k| (at[k] as f32 / 1000.0 - feet[k]).powi(2))
            .sum::<f32>()
            .sqrt();
        ensure!(dist <= block_reach() + REACH_SLACK, "out of reach");
    }
    let [x, y, z] = at.map(|v| v.div_euclid(1_000).div_euclid(CHUNK_SIZE));
    let receipt = CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    // 别人坐着（且还在船边）时不能上也不能收。
    let taken = st.wildlife.riders_of(id).into_iter().any(|p| {
        p != player.0
            && st
                .player_position(PlayerId(p))
                .is_some_and(|f| (0..3).all(|k| (f[k] - at[k] as f32 / 1000.0).abs() < 3.0))
    });
    match op {
        0 => {
            let spot = at.map(|v| v as f32 / 1000.0);
            ensure!(
                super::presence::clear(st, ticket, spot, spot),
                "spot is occupied"
            );
            change_item(st, who, false, &receipt)?;
            st.wildlife.spawn_boat(at, 0).context("spawn refused")?;
        }
        1 => {
            ensure!(!taken, "boat is taken");
            st.wildlife.set_rider(player.0, Some(id));
        }
        2 => st.wildlife.set_rider(player.0, None),
        _ => {
            ensure!(!taken, "boat is taken");
            change_item(st, who, true, &receipt)?;
            st.wildlife.set_rider(player.0, None);
            st.wildlife.despawn(id);
        }
    }
    Ok(receipt)
}

/// 生存模式下扣掉或放回一条船并记日志；创造模式不动背包。
fn change_item(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    give: bool,
    receipt: &CommandReceipt,
) -> Result<()> {
    let player = who.0;
    let snap = st.players.snap(player, st.player_position(player));
    let core = snap.core(player.0).context("player missing")?;
    if core.mode == Mode::Creative {
        return Ok(());
    }
    if !give {
        let held = core.active().held().map(|s| snap.registry().get(s.item));
        ensure!(held.is_some_and(|d| d.key == BOAT_ITEM), "no boat in hand");
    }
    let key = ResKey::plain(BOAT_ITEM.to_owned());
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: if give {
            Op::Give { key, count: 1 }
        } else {
            Op::Take { key, count: 1 }
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow::anyhow!("{r:?}"))?;
    let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    st.log_parts(
        Ledger::Command,
        who,
        Handoff::None,
        parts,
        &receipt.encode(),
    )?;
    let world_now = st.world.now_ms();
    st.players.commit_stage(stage, world_now);
    Ok(())
}
