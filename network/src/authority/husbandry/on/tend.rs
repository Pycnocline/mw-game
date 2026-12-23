//! 照料牲畜命令：挤奶、剪毛、手喂繁殖与催熟幼体。
//! 核对阶段只在牧场草稿上运行且不修改生物世界；先落交接日志，再提交背包、换入草稿并按需出生幼体。

use super::world::Land;
use crate::authority::command::{AuthorityCommand, CommandReceipt};
use crate::authority::handoff::Ledger;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use crate::authority::wildlife::Wildlife;
use anyhow::{anyhow, bail, ensure, Context, Result};
use mw_actions::reach::block_reach;
use mw_journal::Handoff;
use mw_mod_husbandry::host::{
    hunt_yield, AnimalUse, Cell, HusbandryHost, PastureHost, PenPos, Stray, FODDER_ITEM,
};
use mw_mod_husbandry::BREED_RADIUS_MM;
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerRead, PlayerStage};
use mw_runtime::action::{Domain, ResKey, Stage};
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockPos, ChunkPos, AIR, CHUNK_SIZE};

/// 触达余量：操作者位姿与生物位姿各有一刻滞后。
const REACH_SLACK: f32 = 1.0;

struct PlanTendHost<'a> {
    terrain: &'a TerrainSnapshot,
    wildlife: &'a Wildlife,
    land: Land,
    pending_spawn: Option<(String, [i32; 3])>,
}

impl PastureHost for PlanTendHost<'_> {
    fn loaded(&self, pos: PenPos) -> bool {
        let chunk: ChunkPos = BlockPos::new(pos[0], pos[1], pos[2]).chunk();
        self.terrain.chunks.contains_key(&chunk)
    }

    fn seed(&self) -> u64 {
        self.land.seed
    }

    fn cell(&self, pos: PenPos) -> Option<Cell> {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        let block = self.terrain.chunks.get(&at.chunk())?.get(at.local());
        Some(match block {
            AIR => Cell::Open,
            b if Some(b.0) == self.land.grass => Cell::Grass,
            _ => Cell::Other,
        })
    }

    fn strays(&self) -> Vec<Stray> {
        self.wildlife
            .active_actors()
            .into_iter()
            .map(|(id, species, pos_mm)| Stray {
                id,
                species,
                pos_mm,
            })
            .collect()
    }

    fn spawn(&mut self, species: &str, pos_mm: [i32; 3]) -> Option<u64> {
        if self.pending_spawn.is_none() {
            self.pending_spawn = Some((species.to_owned(), pos_mm));
        }
        None
    }

    fn drop_item(&mut self, _: PenPos, _: &str, _: u32) {}

    fn auto_collect(&self) -> bool {
        false
    }
}

fn dist_sq_mm(a: [i32; 3], b: [i32; 3]) -> i128 {
    (0..3)
        .map(|i| (i128::from(a[i]) - i128::from(b[i])).pow(2))
        .sum()
}

fn find_partner(
    host: &HusbandryHost,
    actors: &[(u64, String, [i32; 3])],
    (actor_id, species, pos_mm): (u64, &str, [i32; 3]),
    now_ms: u64,
) -> Option<u64> {
    let max_sq = i128::from(BREED_RADIUS_MM).pow(2);
    actors
        .iter()
        .filter(|(id, sp, _)| *id != actor_id && sp == species)
        .filter(|(id, _, _)| {
            let st = host.animal_status(*id, now_ms);
            st.in_love && st.juvenile_remaining_ms.is_none()
        })
        .filter_map(|(id, _, other)| {
            let d = dist_sq_mm(pos_mm, *other);
            (d <= max_sq).then_some((d, *id))
        })
        .min()
        .map(|(_, id)| id)
}

fn apply_ops(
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

/// 执行 `TendAnimal` 命令：校验目标与触达，试算畜牧交互，先记日志再提交全部状态。
pub(in crate::authority) fn run(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, u64, Digest),
    cmd: &AuthorityCommand,
) -> Result<CommandReceipt> {
    let (player, _, now, _) = who;
    let AuthorityCommand::TendAnimal { actor_id } = *cmd else {
        bail!("not a tend command");
    };
    ensure!(
        st.husbandry.is_some() && st.cur_dim.is_main(),
        "husbandry unavailable"
    );
    st.ensure_player(player, ticket, now)?;
    let actors = st.wildlife.active_actors();
    let (_, species, pos_mm) = actors
        .iter()
        .find(|(id, _, _)| *id == actor_id)
        .cloned()
        .context("animal not found")?;
    ensure!(hunt_yield(&species).is_some(), "not a livestock animal");
    let snap = st.players.snap(player, st.player_position(player));
    let core = snap.core(player.0).context("player missing")?;
    let dist = (0..3)
        .map(|k| (f64::from(pos_mm[k]) / 1_000.0 - core.pose.pos[k]).powi(2))
        .sum::<f64>()
        .sqrt();
    ensure!(
        dist <= f64::from(block_reach() + REACH_SLACK),
        "out of reach"
    );
    let held = core
        .active()
        .held()
        .map(|s| snap.registry().get(s.item).key.as_str())
        .unwrap_or("");
    let creative = core.mode == Mode::Creative;
    let world_now = st.world.now_ms();
    let (_, terrain) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    let pens = st.husbandry.as_ref().context("husbandry")?;
    let mut draft = pens.host.clone();
    let mut plan_host = PlanTendHost {
        terrain,
        wildlife: &st.wildlife,
        land: pens.land,
        pending_spawn: None,
    };
    let outcome = draft.interact_animal(actor_id, &species, held, world_now, &mut plan_host);
    let pending_spawn = plan_host.pending_spawn.take();
    let placements = terrain.placements;
    drop(plan_host);
    let key = |name: &str| ResKey::plain(name.to_owned());
    let take_fodder = || {
        if creative {
            Vec::new()
        } else {
            vec![Op::Take {
                key: key(FODDER_ITEM),
                count: 1,
            }]
        }
    };
    let ops = match outcome {
        AnimalUse::Milked { item, count } | AnimalUse::Sheared { item, count } => {
            vec![Op::Give {
                key: key(item),
                count,
            }]
        }
        AnimalUse::FedLove | AnimalUse::Bred { .. } | AnimalUse::FedJuvenile { .. } => {
            take_fodder()
        }
        AnimalUse::Juvenile { remaining_ms } => bail!("animal is juvenile ({remaining_ms}ms left)"),
        AnimalUse::Cooldown { remaining_ms } => bail!("animal on cooldown ({remaining_ms}ms left)"),
        AnimalUse::AlreadyInLove => bail!("animal already in love"),
        AnimalUse::Ignored => bail!("no livestock interaction"),
    };
    let stage = apply_ops(&snap, player, ops)?;
    drop(snap);
    let [x, y, z] = pos_mm.map(|v| v.div_euclid(1_000).div_euclid(CHUNK_SIZE));
    let receipt = CommandReceipt {
        chunk: ChunkPos::new(x, y, z),
        revision: 0,
        placements,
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
    let partner = pending_spawn
        .is_some()
        .then(|| find_partner(&draft, &actors, (actor_id, &species, pos_mm), world_now))
        .flatten();
    let pens = st.husbandry.as_mut().context("husbandry")?;
    pens.host = draft;
    if let Some((baby_species, mid)) = pending_spawn {
        if let Some(baby_id) = st.wildlife.spawn_kind(&baby_species, mid) {
            if let Some(partner_id) = partner {
                pens.host
                    .mark_bred_pair(actor_id, partner_id, baby_id, &baby_species, world_now);
            } else {
                pens.host
                    .register_juvenile(baby_id, &baby_species, world_now);
            }
        }
    }
    Ok(receipt)
}
