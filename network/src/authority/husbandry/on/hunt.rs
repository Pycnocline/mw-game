//! 打野生牲畜：核对触达与目标，生肉直接入攻击者背包，提交成功后移除生物。
//! 已归属畜栏的牲畜不能打。背包放不下则整条拒绝。

use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_husbandry::host::{hunt_yield, RAW_MEAT_ITEM};
use mw_mod_player::{Intent, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, ResKey};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 触达余量：攻击者位姿与生物位姿各有一刻的滞后。
const REACH_SLACK: f32 = 1.0;

/// 目标不是野生牲畜返回 `None`，交给后续接线处理。
pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Option<Result<CommandReceipt>> {
    let AuthorityCommand::Attack { actor_id } = *cmd else {
        return None;
    };
    let husbandry = st.husbandry.as_ref()?;
    let (_, species, pos_mm) = st
        .wildlife
        .active_actors()
        .into_iter()
        .find(|(id, _, _)| *id == actor_id)?;
    let meat = hunt_yield(&species)?;
    if husbandry.host.penned(actor_id) || !st.cur_dim.is_main() {
        return Some(Err(anyhow!("animal cannot be hunted")));
    }
    Some(hunt(st, ticket, who, (actor_id, pos_mm, meat)))
}

fn hunt(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    (actor_id, pos_mm, meat): (u64, [i32; 3], u32),
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_position(player));
    let feet = mw_mod_player::PlayerRead::core(&snap, player.0)
        .context("player missing")?
        .pose
        .pos;
    let dist = (0..3)
        .map(|k| (f64::from(pos_mm[k]) / 1_000.0 - feet[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    if dist > f64::from(block_reach() + REACH_SLACK) {
        bail!("out of reach");
    }
    let intent = Intent {
        player: player.0,
        expect_rev: None,
        op: Op::Give {
            key: ResKey::plain(RAW_MEAT_ITEM.to_owned()),
            count: meat,
        },
    };
    let checked = PlayerDomain::check(&snap, &intent).map_err(|r| anyhow!("{r:?}"))?;
    let mut stage = PlayerStage::default();
    PlayerDomain::apply(&snap, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    let [x, y, z] = pos_mm.map(|v| v.div_euclid(1_000).div_euclid(CHUNK_SIZE));
    let receipt = CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
                crate::authority::terrain::TERRAIN_ID,
            )
            .map_or(0, |(_, t)| t.placements),
    };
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
    st.wildlife.despawn(actor_id);
    if let Some(husbandry) = st.husbandry.as_mut() {
        husbandry.host.on_actor_removed(actor_id);
        husbandry.startle(pos_mm, world_now);
    }
    Ok(receipt)
}
