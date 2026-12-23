//! 挖掘（占好几格的整机不论挖哪一格，都按主格算）：玩家（磨损、掉落与箱内物入包；创造模式不磨损不掉落）→ 地形（可破坏、工具）→ 容器（清空）。

use crate::base::player_ops::{player_part, Book};
use crate::base::tools::{harvest_outcome, HarvestOutcome};
use crate::base::{BasePlans, BaseViews};
use crate::table::{CONTAINERS, DROPS};
use crate::Part;
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent};
use mw_mod_drops::{DropsDomain, Intent as DropsIntent};
use mw_mod_player::Op;
use mw_mod_terrain::{home, BreakSpec, Intent as TerrainIntent, TerrainDomain};
use mw_runtime::action::{Domain, Ledger, Place, Reason, Reject, ResKey};
use mw_world::AIR;
use std::collections::BTreeMap;

/// `Break.face` 的特殊取值：只拆除，不产出掉落、不核对采集工具（玩法包已认领的方块、工具不够的挖掘）。
pub const BREAK_NO_DROP: u8 = 6;
/// `Break.face` 的特殊取值：掉落落在方块所在格而不进背包（背包放不下整份掉落时）。
pub const BREAK_TO_GROUND: u8 = 7;

fn check_mode(face: u8) -> Result<(), Reject> {
    if face > BREAK_TO_GROUND {
        return Err(Reject::Invalid("挖掘方式无效"));
    }
    Ok(())
}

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
    face: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    check_mode(face)?;
    let pos = home(views.terrain, pos);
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
    let into_bag = face < BREAK_NO_DROP
        && harvest_outcome(views, player, &spec, face) == HarvestOutcome::Harvest;
    for (item, count) in spec.drops.iter().filter(|(_, n)| *n > 0 && into_bag) {
        let key = ResKey::plain(item.clone());
        ops.push((Op::Give { key, count: *count }, Book::BlockDrop));
    }
    if let Some(item) = mw_sandbox::mapping::bonus_drop(reg, &spec.name, pos).filter(|_| into_bag) {
        let key = ResKey::plain(item);
        ops.push((Op::Give { key, count: 1 }, Book::BlockDrop));
    }
    if spec.container.is_some() || mw_mod_containers::lock_slots(&spec.name).is_some_and(|n| n > 0)
    {
        for (key, count) in contents(views, pos) {
            ops.push((Op::Give { key, count }, Book::Transfer));
        }
    }
    player_part(views, player, ops, plans)
}

pub(crate) fn check_terrain(
    views: &BaseViews<'_>,
    _player: u64,
    pos: [i32; 3],
    face: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    check_mode(face)?;
    let pos = home(views.terrain, pos);
    let spec = spec_at(views, pos)?;
    if !spec.breakable() {
        return Err(Reject::Invalid("方块不可破坏"));
    }
    // 能否破坏与能否获得掉落分离：错工具或等级不足仍允许破坏，由 harvest_outcome 抑制掉落。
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
    let pos = home(views.terrain, pos);
    let spec = spec_at(views, pos)?;
    if views.containers.disposal(pos).is_some() {
        return Ok(super::disposal::clear(views, pos, plans));
    }
    if (spec.container.is_none()
        && mw_mod_containers::lock_slots(&spec.name).unwrap_or_default() == 0)
        || views.containers.chest(pos).is_none()
    {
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

/// 掉落落地：只在 `BREAK_TO_GROUND` 时在方块中心生成，账记 `BlockDrop`；创造模式没有掉落。
pub(crate) fn check_drops(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    face: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    let none = Part {
        domain: DROPS,
        reads: Vec::new(),
        writes: Vec::new(),
        ledger: Ledger::default(),
    };
    if face != BREAK_TO_GROUND {
        return Ok(none);
    }
    let spec = spec_at(views, home(views.terrain, pos))?;
    // 防止客户端通过 BREAK_TO_GROUND 绕过采集门槛或显式无掉落配置。
    if harvest_outcome(views, player, &spec, face) != HarvestOutcome::Harvest {
        return Ok(none);
    }
    let mut drops = spec.drops.iter().filter(|(_, n)| *n > 0);
    let (Some((item, count)), None) = (drops.next(), drops.next()) else {
        return Ok(none);
    };
    let intent = DropsIntent::Spawn {
        pos: pos.map(|v| v as f32 + 0.5),
        vel: [0.0, 2.0, 0.0],
        key: ResKey::plain(item.clone()),
        count: *count,
        delay_ms: 400,
    };
    let checked = DropsDomain::check(views.drops, &intent)?;
    plans.drops = Some(checked.plan.clone());
    let mut part = Part::of::<DropsDomain>(&checked);
    // 方块里凭空来的东西记成方块掉落，而不是通用的生成。
    for (_, place, _) in &mut part.ledger.0 {
        if *place == Place::Mint(Reason::Spawn) {
            *place = Place::Mint(Reason::BlockDrop);
        }
    }
    Ok(part)
}
