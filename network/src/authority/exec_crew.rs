//! 工程命令：在指挥台前圈地下令或撤销，在多方块控制器前派人按图搭建。核对人在台前、仓归他用、料能拿来填，再把任务交给工程队。
//!
//! 这里不改地形也不扣料，只排任务，所以没有交接日志。每一格动手时还会再核对一次权限。
//! 下令成不成都用只有本人看得到的公告说明，被拒的命令照常封存为未执行。

use super::command::{chunk_of_block, AuthorityCommand, CommandReceipt};
use super::state::AuthorityState;
use super::terrain::{TerrainSnapshot, TERRAIN_ID};
use anyhow::{anyhow, bail, Result};
use mw_actions::reach::block_reach;
use mw_command::{Area, POST_BLOCK};
use mw_construct::BuildPlan;
use mw_crew::{
    nearest_depot, plan, survey_top, Job, Order, Task, DEPOT_BLOCK, MAX_TASKS, SURVEY_DEPTH,
};
use mw_factory_host::hall_prints_of;
use mw_mod_player::Mode;
use mw_runtime::action::PlaceGate;
use mw_sandbox::mapping::item_for_block;
use mw_session::{Digest, OpId, PlayerId};
use mw_world::{BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, AIR};
use std::collections::BTreeSet;

/// 触达余量：位姿有一刻的滞后，指挥台按格子中心量。
const REACH_SLACK: f32 = 2.0;
/// 一条命令最多圈多少列，免得一次找地面拖慢整个服务器。
const MAX_COLUMNS: i32 = 16_384;

pub(super) fn run_crew(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    who: (PlayerId, OpId, Digest),
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<CommandReceipt> {
    let player = who.0;
    let done = apply(st, ticket, player, cmd, now);
    let text = match &done {
        Ok((_, text)) => text.clone(),
        Err(why) => format!("没有下达：{why}"),
    };
    st.chat.tell(player, text)?;
    super::exec_life::settle(st, who, now, done.map(|(receipt, _)| receipt))
}

/// 核对并派工，给出回执和要告诉玩家的话。
fn apply(
    st: &mut AuthorityState,
    ticket: &[u8; 32],
    player: PlayerId,
    cmd: &AuthorityCommand,
    now: u64,
) -> Result<(CommandReceipt, String)> {
    let AuthorityCommand::Crew { post, order } = cmd else {
        bail!("不是工程命令");
    };
    st.ensure_player(player, ticket, now)?;
    let build = matches!(order, Order::Build | Order::BuildHall | Order::Raise { .. });
    if build {
        near(st, player, *post)?;
    } else {
        at_post(st, player, *post)?;
    }
    let receipt = CommandReceipt {
        chunk: cmd.chunk_pos(),
        revision: 0,
        placements: st
            .world
            .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
            .map_or(0, |(_, t)| t.placements),
    };
    let marks = match order {
        Order::Cancel => {
            let text = match st.crew_cancel(player) {
                0 => "没有进行中的工程".to_owned(),
                n => format!("已撤销工程，剩 {n} 格没做"),
            };
            return Ok((receipt, text));
        }
        Order::Work(marks) => marks.as_slice(),
        Order::Build | Order::BuildHall | Order::Raise { .. } => &[],
    };
    let depot_block = st.block_table.id(DEPOT_BLOCK);
    let depot = nearest_depot(*post, |p| {
        depot_block.is_some() && st.block_at(p) == depot_block
    })
    .ok_or_else(|| {
        anyhow!(
            "{} 8 格内没有工程仓",
            match order {
                Order::Raise { .. } => "终端",
                Order::Build => "控制器",
                _ => "指挥台",
            }
        )
    })?;
    if !st.may_use_depot(player, depot) {
        bail!("你不能使用这个工程仓");
    }
    if build {
        let plan = match *order {
            Order::Raise { print, turn } => hall(st, *post, print, turn)?,
            _ => structure(st, *post, *order == Order::BuildHall)?,
        };
        may_build(st, player, &plan)?;
        let text = format!("已派飞行机搭建，共 {} 格", plan.cells().len());
        st.crew_build(player, depot, plan)?;
        return Ok((receipt, text));
    }
    let tasks = survey(st, player, depot, marks)?;
    if tasks.is_empty() {
        bail!("圈出的地方没有可做的，或者不归你编辑");
    }
    if tasks.len() + st.crew_remaining(player) > MAX_TASKS {
        bail!("任务太多了，先等已有的做完");
    }
    let material = if tasks.iter().any(|t| t.fill) {
        Some(material(st, player)?)
    } else {
        None
    };
    let text = format!("已派出工程单位，共 {} 格", tasks.len());
    st.crew_dispatch(player, depot, tasks, material);
    Ok((receipt, text))
}

/// 人要站在指挥台前，台子也确实在那里。
fn at_post(st: &AuthorityState, player: PlayerId, post: [i32; 3]) -> Result<()> {
    near(st, player, post)?;
    let block = st.block_table.id(POST_BLOCK);
    if block.is_none() || st.block_at(post) != block {
        bail!("这里没有指挥台");
    }
    Ok(())
}

/// 人够得着这一格。
fn near(st: &AuthorityState, player: PlayerId, post: [i32; 3]) -> Result<()> {
    let feet = st
        .player_position(player)
        .ok_or_else(|| anyhow!("还没进入世界"))?;
    let gap: f32 = (0..3)
        .map(|k| (post[k] as f32 + 0.5 - feet[k]).powi(2))
        .sum();
    if gap.sqrt() > block_reach() + REACH_SLACK {
        bail!("离得太远");
    }
    Ok(())
}

/// 控制器处缺的格子。`with_hall` 为真时连外面的配套厂房一起，设备已经搭好也行。
fn structure(st: &mut AuthorityState, at: [i32; 3], with_hall: bool) -> Result<BuildPlan> {
    let blocks = st.physics_blocks()?;
    let factory = st.factory.as_ref();
    let gaps = factory.and_then(|f| f.structure_gaps(at));
    let around = factory.filter(|_| with_hall);
    let around = around.and_then(|f| f.structure_hall(at, &*blocks));
    if gaps.is_none() && around.is_none() {
        bail!("这里没有待搭建的控制器");
    }
    let mut plan = BuildPlan::new(gaps.unwrap_or_default());
    if let Some(around) = around {
        let mut natural = Registry::new();
        mw_worldgen::Palette::register(&mut natural).map_err(|e| anyhow!("{e}"))?;
        plan = plan.with_hall(
            around,
            |p| st.block_at([p.x, p.y, p.z]),
            &*blocks,
            |name| natural.lookup(name).is_some(),
        );
    }
    Ok(plan)
}

/// 厂房终端处照图纸 `print` 还缺的格子。
fn hall(st: &mut AuthorityState, at: [i32; 3], print: u8, turn: u8) -> Result<BuildPlan> {
    let ground = st.crew_ground()?;
    let name = st.block_at(at).and_then(|b| st.block_table.name(b));
    let mut prints = hall_prints_of(name.unwrap_or_default());
    let print = prints.find(|(n, _)| *n == print).map(|(_, p)| p);
    let print = print.ok_or_else(|| anyhow!("这里没有能用这张图纸的厂房终端"))?;
    let at = BlockPos::new(at[0], at[1], at[2]);
    let look = |p: BlockPos| st.block_at([p.x, p.y, p.z]);
    let plan = print.plan(ground.blocks(), at, turn, look);
    let plan = plan.ok_or_else(|| anyhow!("图里有这个世界没有的方块"))?;
    if plan.blocked > 0 {
        bail!(
            "有 {} 格被挡住：先整平设备要占的地方，挪开箱子和机器",
            plan.blocked
        );
    }
    Ok(BuildPlan::new(plan.gaps()))
}

/// 整座都要归他编辑，方块也都要已经解锁，免得搭到一半停住。
fn may_build(st: &mut AuthorityState, player: PlayerId, plan: &BuildPlan) -> Result<()> {
    if plan.cells().is_empty() {
        bail!("已经没有缺的方块");
    }
    let own = |p: &BlockPos| st.grants.owns(player, chunk_of_block(&[p.x, p.y, p.z]));
    if !plan.cells().iter().all(|(p, _)| own(p)) {
        bail!("有一部分不归你编辑");
    }
    let core = st.players.core(player);
    if core.is_some_and(|c| c.mode == Mode::Creative) {
        return Ok(());
    }
    let kinds: BTreeSet<BlockId> = plan.cells().iter().map(|c| c.1).collect();
    for block in kinds.into_iter().filter(|b| *b != AIR) {
        let name = st.block_names.get(block.0 as usize);
        let item = name.and_then(|n| item_for_block(st.players.registry(), n));
        let item = item.ok_or_else(|| anyhow!("图里有不能放置的方块"))?;
        if let Some(why) = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, &item) {
            bail!("{why}");
        }
    }
    Ok(())
}

/// 手持的方块能不能当填方材料：只收地形和普通建材，未解锁的也不行。
fn material(st: &mut AuthorityState, player: PlayerId) -> Result<BlockId> {
    let ground = st.crew_ground()?;
    let core = st.players.core(player);
    let core = core.ok_or_else(|| anyhow!("还没进入世界"))?;
    let creative = core.mode == Mode::Creative;
    let held = core.active().held();
    let held = held.ok_or_else(|| anyhow!("填方要手持材料方块"))?;
    let item = st.players.registry().get(held.item).key.clone();
    let block = ground
        .material_of(&item)
        .ok_or_else(|| anyhow!("手上的东西不能当填方材料"))?;
    let locked = PlaceGate::blocked(&st.place_rules().as_ref(), player.0, &item);
    if let Some(why) = locked.filter(|_| !creative) {
        bail!("{why}");
    }
    Ok(block)
}

/// 逐列找地面排任务。没加载、没有地面或地面不归他编辑的列跳过。
fn survey(
    st: &AuthorityState,
    player: PlayerId,
    depot: [i32; 3],
    marks: &[(Area, Job)],
) -> Result<Vec<Task>> {
    let columns: i32 = marks.iter().map(|(a, _)| a.size()[0] * a.size()[1]).sum();
    if columns > MAX_COLUMNS {
        bail!("一次最多圈 {MAX_COLUMNS} 列");
    }
    let terrain = st
        .world
        .snapshot_of::<TerrainSnapshot>(TERRAIN_ID)
        .ok_or_else(|| anyhow!("地形不可用"))?
        .1;
    // 相邻的格子多半在同一个区块里，记住上一个省得反复查表。
    let mut last: Option<(ChunkPos, Option<&Chunk>)> = None;
    let mut owned: Option<(ChunkPos, bool)> = None;
    let mut tasks = Vec::new();
    for &(area, job) in marks {
        let top = survey_top(job, depot);
        tasks.extend(plan(area, job, |x, z| {
            let y = (top - SURVEY_DEPTH..=top).rev().find(|&y| {
                let at = BlockPos::new(x, y, z);
                let pos = at.chunk();
                let chunk = match last {
                    Some((p, chunk)) if p == pos => chunk,
                    _ => last.insert((pos, terrain.chunks.get(&pos))).1,
                };
                chunk.is_some_and(|c| st.block_table.is_solid(c.get(at.local())))
            })?;
            let pos = chunk_of_block(&[x, y, z]);
            let mine = match owned {
                Some((p, mine)) if p == pos => mine,
                _ => owned.insert((pos, st.grants.owns(player, pos))).1,
            };
            mine.then_some(y)
        }));
    }
    Ok(tasks)
}
