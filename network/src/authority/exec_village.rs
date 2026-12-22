//! 村民命令：请来扣邀请函，成交收付背包物品与工分，送走只限创造模式。
//! 背包改动和村庄改动写进同一条日志，崩溃恢复时一起重做。

use super::command::{AuthorityCommand, CommandReceipt};
use super::handoff::Ledger;
use super::handoff_hook::Part;
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use super::wildlife::village::DOMAIN;
use crate::dimension::DimensionId;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::ResKey;
use mw_runtime::Domain;
use mw_session::{Digest, OpId, PlayerId};
use mw_village::{era_of, OfferBook, Side, INVITE_ITEM, OFFERS_JSON};
use mw_world::environment::DEFAULT_DAY_MS;
use mw_world::{ChunkPos, CHUNK_SIZE};

const INVITE: u8 = 0;
const TRADE: u8 = 1;
/// 触达余量：玩家与村民的位姿各有一刻的滞后。
const REACH_SLACK: f32 = 2.0;

pub(super) fn run_village(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let (player, op, digest) = who;
    let before = st.wildlife.village.clone();
    let done = apply(st, ticket, (player, op, now, digest), cmd);
    if done.is_err() {
        st.wildlife.village = before;
    }
    super::exec_life::settle(st, who, now, done)
}

fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Village {
        op,
        id,
        pos_mm,
        ref offer,
    } = *cmd
    else {
        bail!("not a village command");
    };
    // 额外维度里暂时不住村民：日志里的村庄域只认主世界。
    ensure!(st.cur_dim == DimensionId::main(), "no villagers here");
    st.ensure_player(player, ticket, now)?;
    let feet = st.player_position(player).context("not placed yet")?;
    let at = if op == INVITE {
        pos_mm
    } else {
        st.wildlife
            .villager_pose(id)
            .context("no such villager")?
            .pos_mm
    };
    let dist = (0..3)
        .map(|k| (at[k] as f32 / 1000.0 - feet[k]).powi(2))
        .sum::<f32>()
        .sqrt();
    ensure!(dist <= block_reach() + REACH_SLACK, "out of reach");
    let [x, y, z] = at.map(|v| v.div_euclid(1_000).div_euclid(CHUNK_SIZE));
    let receipt = CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    let snap = st.players.snap(player, st.player_position(player));
    let core = snap.core(player.0).context("player missing")?;
    let creative = core.mode == Mode::Creative;
    let count = |key: &str| {
        let inv = core.active();
        snap.registry().id(key).map_or(0, |i| inv.inv.count(i))
    };
    let pre = st.wildlife.village.rev;
    let (mut change, mut spawned) = (None, None);
    match op {
        INVITE => {
            let spot = at.map(|v| v as f32 / 1000.0);
            ensure!(
                super::presence::clear(st, ticket, spot, spot),
                "spot is occupied"
            );
            if !creative {
                let held = core.active().held().map(|s| snap.registry().get(s.item));
                ensure!(
                    held.is_some_and(|d| d.key == INVITE_ITEM),
                    "no invitation in hand"
                );
                change = Some((false, INVITE_ITEM.to_owned(), 1));
            }
            let home = at.map(|v| v.div_euclid(1_000));
            let new = st.wildlife.spawn_villager(at)?;
            st.wildlife.village.state.settle(new, home);
            spawned = Some(new);
        }
        TRADE => {
            let era = era_of(|k| count(k) > 0);
            let day = st.wildlife.environment().sim_ms() / DEFAULT_DAY_MS;
            let book = OfferBook::from_json(OFFERS_JSON).map_err(|e| anyhow!("{e:?}"))?;
            let village = &mut st.wildlife.village;
            village.state = village.seen_by(player.0);
            let quote = village
                .state
                .quote(&book, id, offer, era, day)
                .map_err(|e| anyhow!("{e:?}"))?;
            village.state.commit(id, &quote);
            village.purses.insert(player.0, village.state.coins);
            village.state.coins = 0;
            let give = quote.side == Side::Buy;
            change = Some((give, quote.item, quote.items));
        }
        _ => {
            ensure!(creative, "only creative can dismiss");
            st.wildlife.village.state.leave(id);
        }
    }
    st.wildlife.village.rev = pre + 1;
    let done = record(st, who, change, pre, &receipt);
    match (&done, spawned) {
        (Err(_), Some(new)) => st.wildlife.despawn(new),
        (Ok(()), _) if op != INVITE && op != TRADE => st.wildlife.despawn(id),
        _ => {}
    }
    done.map(|()| receipt)
}

/// 背包收付（`(给, 物品键, 件数)`）和村庄改动一起记日志再提交。
fn record(
    st: &mut AuthorityState,
    who: (PlayerId, OpId, u64, Digest),
    change: Option<(bool, String, u32)>,
    pre: u64,
    receipt: &CommandReceipt,
) -> Result<()> {
    let player = who.0;
    let mut stage = PlayerStage::default();
    if let Some((give, key, count)) = change {
        let snap = st.players.snap(player, st.player_position(player));
        let key = ResKey::plain(key);
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: if give {
                Op::Give { key, count }
            } else {
                Op::Take { key, count }
            },
        };
        let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    }
    let mut parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
    parts.push(Part {
        name: DOMAIN.to_owned(),
        pre,
        post: pre + 1,
        stage: st.wildlife.village.encode(),
    });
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
