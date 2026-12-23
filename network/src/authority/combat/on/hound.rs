//! 联机工作犬：喂食命令、主人记录、跟随与吠叫。规则与单机同一份（`mw_mod_combat::host`）。
//!
//! 单机只有一名玩家，服务端要记“谁驯服的归谁”：主人表独占 `combat_hound_owners` 域，
//! 不动与单机同字节的 `combat_state`。没有主人的已驯服工作犬（例如单机带来的存档）谁喂归谁。

use super::ground::ServerGround;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::Wildlife;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_journal::Handoff;
use mw_mod_combat::host::{CombatHost, Compass, Feed, HOUND_KIND, HOUND_TAME_ITEM};
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey, Stage};
use mw_runtime::{Reader, StateStore, Writer};
use mw_session::{Digest, OpId, PlayerId};
use std::collections::BTreeMap;

/// 主人表的存储域。
const OWNER_DOMAIN: &str = "combat_hound_owners";

/// 工作犬编号到主人。
pub(super) type Owners = BTreeMap<u64, PlayerId>;

/// 读主人表；读不出按空表起步并记日志。
pub(super) fn load(store: &mut dyn StateStore) -> Result<Owners> {
    let Some(bytes) = store.read_state(OWNER_DOMAIN)? else {
        return Ok(Owners::new());
    };
    Ok(decode(&bytes).unwrap_or_else(|e| {
        eprintln!("mw-network: {OWNER_DOMAIN}: {e}, starting empty");
        Owners::new()
    }))
}

fn decode(bytes: &[u8]) -> Result<Owners, String> {
    let mut r = Reader::new(bytes);
    if r.u8()? != 1 {
        return Err("版本不支持".into());
    }
    let mut out = Owners::new();
    for _ in 0..r.u32()? {
        out.insert(r.u64()?, PlayerId(r.u64()?));
    }
    Ok(out)
}

pub(super) fn save(owners: &Owners, store: &mut dyn StateStore) -> Result<()> {
    let mut w = Writer::new();
    w.u8(1).u32(owners.len() as u32);
    for (hound, player) in owners {
        w.u64(*hound).u64(player.0);
    }
    store.write_state(OWNER_DOMAIN, &w.finish())?;
    Ok(())
}

fn direction(c: Compass) -> &'static str {
    match c {
        Compass::N => "北",
        Compass::NE => "东北",
        Compass::E => "东",
        Compass::SE => "东南",
        Compass::S => "南",
        Compass::SW => "西南",
        Compass::W => "西",
        Compass::NW => "西北",
    }
}

/// 推进工作犬：按主人分组跟随与吠叫。返回要单独告诉主人的话。
pub(super) fn advance(
    (host, owners): (&mut CombatHost, &mut Owners),
    wildlife: &mut Wildlife,
    ground: &ServerGround<'_>,
    players: &[(PlayerId, [f32; 3])],
    (now, dt): (u64, u64),
    sim: Option<&mw_world::sim_range::SimRange>,
) -> Vec<(PlayerId, String)> {
    let live = wildlife.live_ids();
    owners.retain(|id, _| live.contains(id));
    let hounds: Vec<_> = wildlife
        .active_of(HOUND_KIND)
        .into_iter()
        .filter(|(_, pose)| {
            sim.is_none_or(|range| {
                let c = pose.chunk();
                range.contains_arr([c.x, c.y, c.z])
            })
        })
        .collect();
    let mut told = Vec::new();
    for &(player, feet) in players {
        let mine: Vec<_> = hounds
            .iter()
            .filter(|(id, _)| owners.get(id) == Some(&player))
            .copied()
            .collect();
        if mine.is_empty() {
            continue;
        }
        let owner = feet.map(|v| v.floor() as i32);
        let out = host.step_hounds(now, dt, &mine, owner, ground);
        for (id, pose) in out.poses {
            wildlife.set_pose(id, pose);
        }
        for b in out.barks {
            let dir = direction(b.bark.direction);
            told.push((player, format!("工作犬朝{dir}方吠叫")));
        }
    }
    told
}

/// `FeedHound` 命令：手持物取服务端权威值，吃掉的那一份按玩家域差量落日志。
pub(in crate::authority) fn feed(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::FeedHound { actor_id } = *cmd else {
        bail!("not a feed command");
    };
    if st.combat.is_none() || !st.cur_dim.is_main() {
        bail!("combat unavailable");
    }
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_position(player));
    let core = snap.core(player.0).context("player missing")?;
    let slot = core.active().selected;
    let held = core
        .active()
        .held()
        .map(|s| snap.registry().get(s.item).key.clone())
        .context("empty hand")?;
    let hound = st
        .wildlife
        .active_of(HOUND_KIND)
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .context("no such hound")?;
    ensure!(
        super::attack::within_reach(core.pose.pos, hound.pos_mm),
        "out of reach"
    );
    let world_now = st.world.now_ms();
    let combat = st.combat.as_mut().context("combat")?;
    let was_tamed = combat
        .host
        .view()
        .later
        .hounds
        .get(&actor_id)
        .is_some_and(|h| h.tamed());
    let claim = was_tamed && !combat.owners.contains_key(&actor_id);
    ensure!(!was_tamed || claim, "already tamed");
    let mut draft = combat.host.fork();
    let result = draft.feed_hound(world_now, actor_id, &held);
    let (eaten, text) = match result {
        Feed::Void => bail!("hound not tracked"),
        Feed::Reset => (false, "工作犬不肯吃，之前喂的不算了".to_owned()),
        Feed::Progress(n) => (true, format!("工作犬吃下了（{n}/3）")),
        Feed::Tamed => (
            !claim && held == HOUND_TAME_ITEM,
            "工作犬认你做主人了".to_owned(),
        ),
    };
    // 创造模式不扣物品。
    let mut stage = PlayerStage::default();
    if eaten && core.mode != Mode::Creative {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op: Op::TakeSlot {
                slot: u16::try_from(slot).context("slot")?,
                key: ResKey::plain(held),
                count: 1,
            },
        };
        let view: &(dyn PlayerRead + 'static) = &snap;
        let checked = PlayerDomain::check(view, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(view, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    }
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: 0,
        placements: 0,
    };
    if !Stage::is_empty(&stage) {
        let parts: Vec<_> = st.player_part(player, &stage).into_iter().collect();
        st.log_parts(
            Ledger::Command,
            who,
            Handoff::None,
            parts,
            &receipt.encode(),
        )?;
        st.players.commit_stage(stage, world_now);
    }
    let combat = st.combat.as_mut().context("combat")?;
    combat.host = draft;
    if result == Feed::Tamed {
        combat.owners.insert(actor_id, player);
        // 驯服后不再自己游走，位置只随主人。
        st.wildlife.freeze(actor_id);
    }
    let _ = st.chat.tell(player, text);
    Ok(receipt)
}
