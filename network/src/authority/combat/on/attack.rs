//! `Attack` 命令：核对触达与目标，在宿主副本上结算伤害，提交成功后换入。
//!
//! 伤害取服务端权威手持物，与单机同一张武器表；击倒后移除生物并把骨头直接放进攻击者的背包。
//! 命中本身只改战斗状态与生物台账，不进交接日志，状态随安全边界落盘；有骨头入包时按玩家域差量落日志。

use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_combat::host::{Strike, BONE_ITEM, HOUND_KIND, MOB_KINDS, SHOCK_POWDER_ITEM};
use mw_mod_economy::host::horizontal_blocks;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey, Stage};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{ChunkPos, CHUNK_SIZE};

/// 触达余量：攻击者位姿与生物位姿各有一刻的滞后，比方块触达多放宽一格。
const REACH_SLACK: f32 = 1.0;

fn player_stage(
    snap: &(dyn PlayerRead + 'static),
    player: PlayerId,
    ops: Vec<Op>,
) -> Result<PlayerStage> {
    let mut stage = PlayerStage::default();
    for op in ops {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op,
        };
        let checked = PlayerDomain::check(snap, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(snap, &mut stage, &checked.plan).map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(stage)
}

/// 脚底到脚底的距离：身高相近，免得依赖眼高常量。
pub(super) fn within_reach(feet: [f64; 3], pos_mm: [i32; 3]) -> bool {
    let dist = (0..3)
        .map(|k| (pos_mm[k] as f64 / 1_000.0 - feet[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    dist <= f64::from(block_reach() + REACH_SLACK)
}

/// 创造模式清除敌怪或工作犬；战斗状态在下一步按台账自行清掉。
fn clear(st: &mut AuthorityState, feet: [f64; 3], actor_id: u64) -> Result<CommandReceipt> {
    let pose = st
        .wildlife
        .active_of_any(&[&MOB_KINDS[..], &[HOUND_KIND]].concat())
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .context("no such hostile mob")?;
    if !within_reach(feet, pose.pos_mm) {
        bail!("out of reach");
    }
    st.wildlife.kill(actor_id);
    let kills = st.combat.as_ref().context("combat")?.host.view().kills;
    Ok(CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: kills,
        placements: 0,
    })
}

/// 工作犬不会死，被打只倒下一分钟；不改任何背包，不进日志。
fn strike_hound(st: &mut AuthorityState, feet: [f64; 3], actor_id: u64) -> Result<CommandReceipt> {
    let hound = st
        .wildlife
        .active_of(HOUND_KIND)
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .context("no such hostile mob")?;
    if !within_reach(feet, hound.pos_mm) {
        bail!("out of reach");
    }
    let now = st.world.now_ms();
    let combat = st.combat.as_mut().context("combat")?;
    if !combat.host.hurt_hound(now, actor_id) {
        bail!("attack had no effect");
    }
    st.wildlife.mark_hurt(actor_id);
    Ok(CommandReceipt {
        chunk: ChunkPos::new(0, 0, 0),
        revision: st.combat.as_ref().context("combat")?.host.view().kills,
        placements: 0,
    })
}

pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::Attack { actor_id } = *cmd else {
        bail!("not an attack command");
    };
    if st.combat.is_none() || !st.cur_dim.is_main() {
        bail!("combat unavailable");
    }
    st.ensure_player(player, ticket, now)?;
    let snap = st.players.snap(player, st.player_position(player));
    let core = snap.core(player.0).context("player missing")?;
    let feet = core.pose.pos;
    let held = core
        .active()
        .held()
        .map(|s| snap.registry().get(s.item).key.clone());
    // 创造模式一下清除，不结算伤害和掉落。
    if core.mode == Mode::Creative {
        return clear(st, feet, actor_id);
    }
    if st.wildlife.is_kind(actor_id, HOUND_KIND) {
        return strike_hound(st, feet, actor_id);
    }
    let mob = st
        .wildlife
        .active_of_any(&MOB_KINDS)
        .into_iter()
        .find(|&(id, _)| id == actor_id)
        .map(|(_, pose)| pose)
        .context("no such hostile mob")?;
    if !within_reach(feet, mob.pos_mm) {
        bail!("out of reach");
    }
    let chunk = {
        let [x, y, z] = mob
            .pos_mm
            .map(|v| v.div_euclid(1_000).div_euclid(CHUNK_SIZE));
        ChunkPos::new(x, y, z)
    };
    let world_now = st.world.now_ms();
    let combat = st.combat.as_mut().context("combat")?;
    if !combat.host.player_can_attack(world_now, player.0) {
        bail!("attack on cooldown");
    }
    let attacker_pos_mm = feet.map(|v| (v * 1_000.0).round() as i32);
    let mut draft = combat.host.fork();
    draft.note_player_attack(world_now, player.0);
    draft.player_struck(world_now, player.0);
    let (strike, pushed) = draft.melee_strike(
        world_now,
        actor_id,
        &mob,
        held.as_deref(),
        attacker_pos_mm,
        false,
    );
    let kills = draft.view().kills;
    // 骨头放不下就丢，不让满包的玩家打不死怪。创造模式与单机一样照掉。
    let mut eco_draft = None;
    let loot = match strike {
        Strike::Void => bail!("attack had no effect"),
        Strike::Immune => bail!("target is invulnerable"),
        Strike::Hit => None,
        Strike::Killed {
            loot,
            powder,
            affixes,
        } => {
            let kill_xp = mw_actions::enchant::mob_kill_xp(affixes > 0);
            let mut gives = vec![
                Op::Give {
                    key: ResKey::plain(BONE_ITEM.to_owned()),
                    count: loot,
                },
                Op::AwardXp { amount: kill_xp },
            ];
            if powder > 0 {
                gives.push(Op::Give {
                    key: ResKey::plain(SHOCK_POWDER_ITEM.to_owned()),
                    count: powder,
                });
            }
            // 精英奖励袋：在账本副本上开袋，袋内物品并入同一次入包；入包失败时账本副本不换入。
            let bag = match st.economy.as_ref() {
                Some(eco) if affixes > 0 => {
                    let dist = horizontal_blocks(mob.pos_mm.map(i64::from));
                    Some(
                        eco.elite_bag(world_now, (actor_id, player.0), (affixes, dist), |op| {
                            player_stage(&snap, player, vec![op.clone()]).is_ok()
                        }),
                    )
                }
                _ => None,
            };
            let bag_gives = bag.as_ref().map_or(Vec::new(), |(_, g)| g.clone());
            let with_bag = [gives.clone(), bag_gives].concat();
            match player_stage(&snap, player, with_bag) {
                Ok(stage) => {
                    eco_draft = bag.map(|(ledger, _)| ledger);
                    Some(stage)
                }
                // 放不下就丢，不让满包的玩家打不死怪；震荡粉或战利品放不下时，仍发放击杀历练。
                Err(_) => player_stage(&snap, player, gives.clone())
                    .or_else(|_| player_stage(&snap, player, gives[..2].to_vec()))
                    .or_else(|_| player_stage(&snap, player, vec![Op::AwardXp { amount: kill_xp }]))
                    .ok(),
            }
        }
    };
    let placements = st
        .world
        .snapshot_of::<crate::authority::terrain::TerrainSnapshot>(
            crate::authority::terrain::TERRAIN_ID,
        )
        .map_or(0, |(_, t)| t.placements);
    let receipt = CommandReceipt {
        chunk,
        revision: kills,
        placements,
    };
    if let Some(stage) = loot.filter(|s| !Stage::is_empty(s)) {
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
    if let Some(combat) = st.combat.as_mut() {
        combat.host = draft;
    }
    if let (Some(eco), Some(ledger)) = (st.economy.as_mut(), eco_draft) {
        eco.host = ledger;
    }
    if matches!(strike, Strike::Killed { .. }) {
        st.wildlife.kill(actor_id);
    } else {
        st.wildlife.mark_hurt(actor_id);
        if let Some(pose) = pushed {
            st.wildlife.set_pose(actor_id, pose);
        }
    }
    Ok(receipt)
}
