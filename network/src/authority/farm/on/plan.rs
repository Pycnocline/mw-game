//! 经现有 `Use` 与 `Break` 命令的农耕钩子：开垦、种植、收获，以及拆除后的状态同步。
//! 钩子在核对阶段只改宿主的草稿，提交成功后才由 [`settle`] 换入，失败则丢弃。

use super::grid::ServerGrid;
use super::FarmServer;
use crate::authority::command::AuthorityCommand;
use crate::authority::exec_act::Planned;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim, Sight};
use mw_actions::Outcome;
use mw_mod_farm::host::{crop_stage_of, sapling_blocks, stage_block_name, use_kind, Env, UseKind};
use mw_mod_farm::host::{COMPOST, FARMLAND_BLOCK, PRODUCE_WHEAT, SEED_WHEAT};
use mw_mod_player::{Intent, Mode, Op, PlayerDomain, PlayerStage};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{BlockId, BlockPos, ChunkPos, AIR, CHUNK_SIZE};

fn is_plant(views: &BaseViews<'_>, names: &[String], pos: [i32; 3]) -> bool {
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| names.get(b.0 as usize));
    name.is_some_and(|n| crop_stage_of(n).is_some() || sapling_blocks().any(|s| s == n))
}

/// 命令开始前清掉上一次遗留的草稿。
pub(in crate::authority) fn begin(st: &mut AuthorityState) {
    if let Some(farm) = st.farm.as_mut() {
        farm.pending = None;
    }
}

/// 拆除命令的目标：提交后目标格已是空气，所以提交前先记下是什么。
pub(in crate::authority) struct Broken {
    pos: [i32; 3],
    name: String,
}

/// 拆除命令指向农耕方块时记下目标。
pub(in crate::authority) fn peek_break(
    st: &AuthorityState,
    cmd: &AuthorityCommand,
) -> Option<Broken> {
    st.farm.as_ref()?;
    let AuthorityCommand::Break { pos, .. } = *cmd else {
        return None;
    };
    let name = block_name(st, pos)?;
    (name == FARMLAND_BLOCK || crop_stage_of(&name).is_some()).then_some(Broken { pos, name })
}

fn block_name(st: &AuthorityState, pos: [i32; 3]) -> Option<String> {
    let (_, snap) = st.world.snapshot_of::<TerrainSnapshot>(TERRAIN_ID)?;
    block_name_in(snap, &st.block_names, pos)
}

/// 地形快照里某格的方块名；区块未装入返回 `None`。
pub(super) fn block_name_in(
    snap: &TerrainSnapshot,
    names: &[String],
    pos: [i32; 3],
) -> Option<String> {
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    let chunk = snap.chunks.get(&ChunkPos::new(x, y, z))?;
    let local = BlockPos::new(pos[0], pos[1], pos[2]).local();
    names.get(chunk.get(local).0 as usize).cloned()
}

fn bp(pos: [i32; 3]) -> BlockPos {
    BlockPos::new(pos[0], pos[1], pos[2])
}

fn player_stage(views: &BaseViews<'_>, player: PlayerId, ops: Vec<Op>) -> Result<PlayerStage> {
    let mut stage = PlayerStage::default();
    for op in ops {
        let intent = Intent {
            player: player.0,
            expect_rev: None,
            op,
        };
        let checked = PlayerDomain::check(views.player, &intent).map_err(|r| anyhow!("{r:?}"))?;
        PlayerDomain::apply(views.player, &mut stage, &checked.plan)
            .map_err(|r| anyhow!("{r:?}"))?;
    }
    Ok(stage)
}

/// 主手点方块：开垦、种植或收获。不属于农耕的交互返回 `None`，交给基础规则。
pub(in crate::authority) fn plan_use(
    st: &mut AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
    expect_rev: u64,
    now: u64,
) -> Result<Option<Planned>> {
    if st.farm.is_none() {
        return Ok(None);
    }
    let Some(name) = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize).cloned())
    else {
        return Ok(None);
    };
    let core = views.player.core(player.0).context("player missing")?;
    let held_key = core
        .active()
        .held()
        .map(|s| views.player.registry().get(s.item).key.clone());
    let Some(kind) = use_kind(&name, held_key.as_deref()) else {
        return Ok(None);
    };
    let creative = core.mode == Mode::Creative;
    // 与基础规则同样的触达与视线核对：目标是被作用的实心方块。
    let eye = views.eye(player.0).context("player missing")?;
    // 作物和树苗挡不住视线：否则一块田里前排种下后，后排既种不了也收不到。
    let blocks_sight = |p: [i32; 3]| {
        if p == pos {
            views.terrain.selectable(p)
        } else {
            views.terrain.solid(p) && !is_plant(views, &st.block_names, p)
        }
    };
    check_aim(eye, pos, Sight::Block, &blocks_sight).map_err(|r| anyhow!("rejected: {r:?}"))?;
    let chunk = ChunkPos::new(
        pos[0].div_euclid(CHUNK_SIZE),
        pos[1].div_euclid(CHUNK_SIZE),
        pos[2].div_euclid(CHUNK_SIZE),
    );
    if expect_rev != 0 && views.terrain.chunk_rev([chunk.x, chunk.y, chunk.z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    let farm = st.farm.as_mut().context("farm")?;
    let mut draft = farm.host.clone();
    let (_, snap) = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .context("terrain unavailable")?;
    let grid = ServerGrid {
        terrain: snap,
        water: &farm.water,
    };
    let view = st.wildlife.environment().view(&farm.weather);
    let env = Env {
        seed: farm.seed,
        weather: &farm.weather,
        view: &view,
    };
    let mut stages = BaseStages::default();
    let set = |stages: &mut BaseStages, at: [i32; 3], block: u32| {
        stages.terrain.set(at, BlockId(block));
    };
    let key = |name: &str| ResKey::plain(name.to_owned());
    match kind {
        UseKind::Till => {
            set(&mut stages, pos, farm.ids[0]);
            draft.till(bp(pos), now);
            draft.mark_dirty(bp(pos).chunk());
        }
        UseKind::Plant => {
            let above = [pos[0], pos[1] + 1, pos[2]];
            if views.terrain.block(above) != Some(AIR) {
                bail!("target not free");
            }
            let ops = if creative {
                Vec::new()
            } else {
                vec![Op::Take {
                    key: key(SEED_WHEAT),
                    count: 1,
                }]
            };
            stages.player = player_stage(views, player, ops)?;
            // 耕地没有记录（崩溃重放后丢了状态）时先补开垦。
            if draft.cell(bp(pos)).is_none() {
                draft.till(bp(pos), now);
            }
            draft.plant_cell(bp(pos), now);
            let (_, stage) = draft.refresh(&grid, env, bp(pos), now);
            let id = farm.ids[usize::from(stage.unwrap_or(1).clamp(1, 4))];
            set(&mut stages, above, id);
        }
        UseKind::PlantSapling(sapling) => {
            let above = [pos[0], pos[1] + 1, pos[2]];
            if views.terrain.block(above) != Some(AIR) {
                bail!("target not free");
            }
            let block = st.block_names.iter().position(|n| n == sapling);
            let block = block.context("sapling block missing")?;
            let item = sapling.strip_prefix("base:").unwrap_or(sapling);
            let ops = if creative {
                Vec::new()
            } else {
                vec![Op::Take {
                    key: key(item),
                    count: 1,
                }]
            };
            stages.player = player_stage(views, player, ops)?;
            draft.plant_sapling(bp(above), now);
            set(&mut stages, above, block as u32);
        }
        UseKind::Feed => {
            let down = if crop_stage_of(&name).is_some() { 1 } else { 0 };
            let ground = bp([pos[0], pos[1] - down, pos[2]]);
            draft.refresh(&grid, env, ground, now);
            if !draft.feed(ground, now) {
                return Ok(None);
            }
            let ops = if creative {
                Vec::new()
            } else {
                vec![Op::Take {
                    key: key(COMPOST),
                    count: 1,
                }]
            };
            stages.player = player_stage(views, player, ops)?;
        }
        UseKind::Harvest => {
            let below = [pos[0], pos[1] - 1, pos[2]];
            if draft.cell(bp(below)).is_none_or(|c| c.state.is_none()) {
                return Ok(None);
            }
            draft.refresh(&grid, env, bp(below), now);
            let Some(count) = draft.harvest(bp(below), now) else {
                return Ok(None);
            };
            let ops = vec![
                Op::Give {
                    key: key(PRODUCE_WHEAT),
                    count,
                },
                Op::Give {
                    key: key(SEED_WHEAT),
                    count: 1,
                },
            ];
            stages.player = player_stage(views, player, ops)?;
            set(&mut stages, pos, farm.ids[1]);
        }
    }
    farm.pending = Some(draft);
    Ok(Some(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk,
    }))
}

/// 命令提交成功后：换入草稿，并把拆除同步给宿主。
pub(in crate::authority) fn settle(st: &mut AuthorityState, broken: Option<Broken>, now: u64) {
    let Some(farm) = st.farm.as_mut() else {
        return;
    };
    if let Some(draft) = farm.pending.take() {
        farm.host = draft;
    }
    let Some(Broken { pos, name }) = broken else {
        return;
    };
    if let Some(stage) = crop_stage_of(&name) {
        farm.host.break_crop(bp(pos), stage, now);
        return;
    }
    if farm.host.break_farmland(bp(pos), now) == Some(true) {
        let above = [pos[0], pos[1] + 1, pos[2]];
        if block_name(st, above).is_some_and(|n| crop_stage_of(&n).is_some()) {
            if let Err(e) = st.farm_write(&[(above, st.block_names[0].clone())]) {
                eprintln!("farm: removing the crop above a broken field failed: {e}");
            }
        }
    }
}

impl FarmServer {
    pub(super) fn stage_name(stage: u8) -> &'static str {
        stage_block_name(stage)
    }
}
