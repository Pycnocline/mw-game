//! 挖掘（占好几格的整机不论挖哪一格，都按主格算）：玩家（磨损与箱内物转入；创造模式不磨损不掉落）→ 地形（可破坏、工具）→ 容器（清空）→ 掉落（生存产物一律落在方块位置，400 ms 拾取延迟）。

use crate::base::player_ops::{player_part, Book};
use crate::base::tools::{harvest_outcome, held_mining_tool, HarvestOutcome};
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

/// 生存模式下挖掘 `pos` 处方块应产出的全部物品（单机、服务端与地面掉落模式共用）。
///
/// 剪刀完整回收与普通清理（纤维、树苗、麦种）互斥，防止放回再剪循环增产。
/// 副手剪刀不参与 `held_mining_tool`；创造模式、`BREAK_NO_DROP` 和显式无掉落均为空。
fn planned_drops(
    views: &BaseViews<'_>,
    player: u64,
    spec: &BreakSpec,
    pos: [i32; 3],
    face: u8,
) -> Vec<(ResKey, u32)> {
    if views.creative(player)
        || face == BREAK_NO_DROP
        || mw_sandbox::mapping::is_no_drop(&spec.name)
    {
        return Vec::new();
    }
    let reg = views.player.registry();
    let mut out = Vec::new();
    match mw_sandbox::mapping::drop_rule_for_block(reg, &spec.name) {
        mw_sandbox::mapping::DropRule::SpecialTool { tool, item } => {
            let qualified =
                held_mining_tool(views, player).is_some_and(|t| t.kind == tool && t.tier >= 1);
            if qualified {
                out.push((ResKey::plain(item), 1));
            } else {
                if let Some(base) = mw_sandbox::mapping::clear_drop(reg, &spec.name) {
                    out.push((ResKey::plain(base), 1));
                }
                if let Some(bonus) = mw_sandbox::mapping::bonus_drop(reg, &spec.name, pos) {
                    out.push((ResKey::plain(bonus), 1));
                }
            }
        }
        mw_sandbox::mapping::DropRule::Default(_)
        | mw_sandbox::mapping::DropRule::Override(_)
        | mw_sandbox::mapping::DropRule::None => {
            if harvest_outcome(views, player, spec, face) != HarvestOutcome::Harvest {
                return Vec::new();
            }
            for (item, count) in spec.drops.iter().filter(|(_, n)| *n > 0) {
                out.push((ResKey::plain(item.clone()), *count));
            }
            if let Some(bonus) = mw_sandbox::mapping::bonus_drop(reg, &spec.name, pos) {
                out.push((ResKey::plain(bonus), 1));
            }
        }
    }
    out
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
    // 生存模式方块产物一律由 `check_drops` 掉在方块位置，不直接进背包。
    if !creative
        && views
            .held(player)
            .is_some_and(|h| reg.get(h.item).tool.is_some())
    {
        ops.push((Op::WearHeld { amount: 1 }, Book::Keep));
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

/// 掉落落地：所有允许产出的生存挖掘产物（含剪刀完整回收、普通清理纤维与额外概率掉落、双份半砖）
/// 均在方块中心生成，沿用 400 ms 游戏时间拾取延迟，按堆叠上限拆分；账记 `BlockDrop`。
/// 创造模式与无掉落模式不生成。
pub(crate) fn check_drops(
    views: &BaseViews<'_>,
    player: u64,
    pos: [i32; 3],
    face: u8,
    plans: &mut BasePlans,
) -> Result<Part, Reject> {
    check_mode(face)?;
    let none = Part {
        domain: DROPS,
        reads: Vec::new(),
        writes: Vec::new(),
        ledger: Ledger::default(),
    };
    let home_pos = home(views.terrain, pos);
    let spec = spec_at(views, home_pos)?;
    // 与主手剪刀和普通清理互斥规则统一走 planned_drops；face 无法绕过门槛、创造或显式无掉落。
    let allowed = planned_drops(views, player, &spec, home_pos, face);
    if allowed.is_empty() {
        return Ok(none);
    }
    // 按堆叠上限拆成若干堆，避免单堆超限或遗漏。
    let mut chunks = Vec::new();
    for (key, mut left) in allowed {
        let max = views
            .drops
            .max_stack(&key.item)
            .ok_or(Reject::Invalid("物品未登记"))?;
        if max == 0 {
            return Err(Reject::Invalid("物品堆叠上限无效"));
        }
        while left > 0 {
            let n = left.min(max);
            left -= n;
            chunks.push((key.clone(), n));
        }
    }
    let total = chunks.len();
    if total as u64 > u64::from(views.drops.room()) {
        return Err(Reject::Invalid("地面掉落已满"));
    }
    let center = pos.map(|v| v as f32 + 0.5);
    let (mut reads, mut writes, mut ledger) = (Vec::new(), Vec::new(), Ledger::default());
    for (idx, (key, count)) in chunks.into_iter().enumerate() {
        let vel = if total == 1 {
            [0.0, 2.0, 0.0]
        } else {
            let angle = (idx as f32) * 2.399_963;
            [angle.cos() * 0.6, 2.0, angle.sin() * 0.6]
        };
        let intent = DropsIntent::Spawn {
            pos: center,
            vel,
            key,
            count,
            delay_ms: 400,
        };
        let checked = DropsDomain::check(views.drops, &intent)?;
        if plans.drops.is_none() {
            plans.drops = Some(checked.plan.clone());
        } else {
            plans.extra_drops.push(checked.plan.clone());
        }
        if reads.is_empty() {
            reads = checked.reads;
            writes = checked.writes;
        }
        // 方块里凭空来的东西记成方块掉落，而不是通用的生成。
        for (key, place, delta) in checked.ledger.0 {
            let place = if place == Place::Mint(Reason::Spawn) {
                Place::Mint(Reason::BlockDrop)
            } else {
                place
            };
            ledger.push(key, place, delta);
        }
    }
    Ok(Part {
        domain: DROPS,
        reads,
        writes,
        ledger,
    })
}
