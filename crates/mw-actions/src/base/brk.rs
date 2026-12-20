//! 挖掘：玩家（磨损、掉落与箱内物入包；创造模式不磨损不掉落）→ 地形（可破坏、工具）→ 容器（清空）。

use crate::base::player_ops::{player_part, Book};
use crate::base::tools::check_tool;
use crate::base::{BasePlans, BaseViews};
use crate::table::CONTAINERS;
use crate::Part;
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent};
use mw_mod_player::Op;
use mw_mod_terrain::{BreakSpec, Intent as TerrainIntent, TerrainDomain};
use mw_runtime::action::{Domain, Ledger, Reject, ResKey};
use mw_world::AIR;
use std::collections::BTreeMap;

fn spec_at(views: &BaseViews<'_>, pos: [i32; 3]) -> Result<BreakSpec, Reject> {
    let block = views.terrain.block(pos).ok_or(Reject::Missing)?;
    if block == AIR {
        return Err(Reject::Missing);
    }
    views
        .terrain
        .break_spec(block)
        .ok_or(Reject::Invalid("方块未登记"))
}

/// 容器里现有的全部物品，按物品键合并。
fn contents(views: &BaseViews<'_>, pos: [i32; 3]) -> BTreeMap<ResKey, u32> {
    let mut all = BTreeMap::new();
    for (key, n) in views
        .containers
        .chest(pos)
        .map(|c| c.keyed())
        .unwrap_or_default()
        .into_iter()
        .flatten()
    {
        *all.entry(key).or_insert(0u32) += n;
    }
    all
}

pub(crate) fn check_player(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let spec = spec_at(views, pos)?;
    let reg = views.player.registry();
    let creative = views.creative(player);
    let mut ops = Vec::new();
    // 创造模式瞬间破坏：不磨损、不掉落；容器里的东西仍转入背包。
    if !creative
        && views
            .held(player)
            .is_some_and(|h| reg.get(h.item).tool.is_some())
    {
        ops.push((Op::WearHeld { amount: 1 }, Book::Keep));
    }
    for (item, count) in spec.drops.iter().filter(|(_, n)| *n > 0 && !creative) {
        let key = ResKey::plain(item.clone());
        ops.push((Op::Give { key, count: *count }, Book::BlockDrop));
    }
    if spec.container.is_some() {
        for (key, count) in contents(views, pos) {
            ops.push((Op::Give { key, count }, Book::Transfer));
        }
    }
    player_part(views, player, ops, plans)
}

pub(crate) fn check_terrain(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let spec = spec_at(views, pos)?;
    if !spec.breakable() {
        return Err(Reject::Invalid("方块不可破坏"));
    }
    check_tool(views, player, &spec)?;
    let intent = TerrainIntent::Remove { pos, expect: None };
    let checked = TerrainDomain::check(views.terrain, &intent)?;
    plans.terrain = Some(checked.plan.clone());
    Ok(Part::of::<TerrainDomain>(&checked))
}

pub(crate) fn check_containers(
    views: &BaseViews<'_>,
    pos: [i32; 3],
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let spec = spec_at(views, pos)?;
    if spec.container.is_none() || views.containers.chest(pos).is_none() {
        return Ok(Part {
            domain: CONTAINERS,
            reads: Vec::new(),
            writes: Vec::new(),
            ledger: Ledger::default(),
        });
    }
    let intent = BoxIntent::Clear { pos, expect: None };
    let checked = ContainersDomain::check(views.containers, &intent)?;
    plans.containers = Some(checked.plan.clone());
    Ok(Part::of::<ContainersDomain>(&checked))
}
