//! 撬开遗迹里封存的宝箱：同一次提交里换成普通箱子并装入内容。
//! 内容规则在 `mw-ruins`，与单机同一份。

use super::exec_act::Planned;
use super::state::AuthorityState;
use anyhow::{anyhow, bail, Context, Result};
use mw_actions::base::{BaseStages, BaseViews};
use mw_actions::reach::{check_aim_within, Sight};
use mw_actions::Outcome;
use mw_mod_containers::{ContainersDomain, Plan, CHEST_SLOTS};
use mw_runtime::action::{Domain, Ledger, ResKey};
use mw_session::PlayerId;
use mw_world::{BlockId, ChunkPos, CHUNK_SIZE};
use mw_worldgen::terrain::LayeredTerrain;

/// 主手点着封存宝箱时给出换箱装货的计划；点的是别的东西返回 `None`。
pub(super) fn plan_use(
    st: &AuthorityState,
    views: &BaseViews<'_>,
    player: PlayerId,
    pos: [i32; 3],
    expect_rev: u64,
) -> Result<Option<Planned>> {
    let name = views
        .terrain
        .block(pos)
        .and_then(|b| st.block_names.get(b.0 as usize));
    if name.is_none_or(|n| n != mw_ruins::CHEST_BLOCK) {
        return Ok(None);
    }
    let eye = views.eye(player.0).context("player missing")?;
    let boxes = |p: [i32; 3]| {
        if views.terrain.solid(p) {
            vec![mw_world::state::Aabb::FULL]
        } else {
            Vec::new()
        }
    };
    check_aim_within(views.reach(player.0), eye, pos, Sight::Block, &boxes)
        .map_err(|r| anyhow!("rejected: {r:?}"))?;
    let [x, y, z] = pos.map(|v| v.div_euclid(CHUNK_SIZE));
    if expect_rev != 0 && views.terrain.chunk_rev([x, y, z]) != Some(expect_rev) {
        bail!("stale chunk revision");
    }
    let chest = st.block_names.iter().position(|n| n == "base:chest");
    let chest = BlockId(chest.context("chest block missing")? as u32);
    let mut stages = BaseStages::default();
    stages.terrain.set(pos, chest);
    let loot = mw_ruins::home_chest_loot(
        st.angling.dim_seed(&st.cur_dim),
        &LayeredTerrain::default(),
        pos.map(i64::from),
    );
    let create = Plan::Create {
        pos,
        slots: CHEST_SLOTS as u32,
        furnace: false,
    };
    let put = Plan::Put {
        pos,
        stacks: loot
            .iter()
            .map(|s| (ResKey::plain(s.item.to_owned()), s.count))
            .collect(),
    };
    for plan in [create, put] {
        ContainersDomain::apply(views.containers, &mut stages.containers, &plan)
            .map_err(|r| anyhow!("loot rejected: {r:?}"))?;
    }
    Ok(Some(Planned {
        outcome: Outcome {
            stages,
            ledger: Ledger::default(),
            pins: Vec::new(),
            touched: Vec::new(),
            output: Vec::new(),
            handoff: None,
        },
        chunk: ChunkPos::new(x, y, z),
    }))
}
