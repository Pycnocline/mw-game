//! 死亡：体征（标记已处理）→ 玩家（扣成功移入量）→ 地形（放箱）→ 容器（创建并放入）。
//!
//! 同一 `(玩家, 死亡序号)` 只办一次：体征记录的 `relic_done` 已置位、序号已过期，
//! 或玩家已重生，都返回空操作。创造模式只标记，不放箱。
//! 玩家只扣实际放进箱子的量，放不下的留在身上，账为「背包 −、容器 +」。

use super::relic::{self, RelicPlan};
use super::{LifePlans, LifeViews};
use crate::base::player_ops::{player_part, Book};
use crate::table::{CONTAINERS, PLAYER, TERRAIN};
use crate::Part;
use mw_mod_containers::{ContainersDomain, Intent as BoxIntent, Kind, Plan as BoxPlan};
use mw_mod_player::{Mode, Op};
use mw_mod_terrain::{Intent as TerrainIntent, TerrainDomain};
use mw_mod_vitals::{scope, Intent as VitalsIntent, Op as VitalsOp, VitalsDomain};
use mw_runtime::action::{Domain, Ledger, Pin, Place, Reject};

/// 死亡处理的方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DieMode {
    /// 已处理过或已过期，什么都不做。
    Noop,
    /// 创造模式，只标记。
    Creative,
    /// 生存模式，放遗物箱并搬走背包。
    Survival,
}

/// 一次死亡处理的结论。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DieNote {
    /// 处理方式。
    pub mode: DieMode,
    /// 死亡序号。
    pub seq: u64,
    /// 遗物箱规划，没有则为 `None`。
    pub relic: Option<RelicPlan>,
}

fn blank(domain: &'static str) -> Part {
    Part {
        domain,
        reads: Vec::new(),
        writes: Vec::new(),
        ledger: Ledger::default(),
    }
}

pub(crate) fn check_vitals(
    v: &LifeViews<'_>,
    player: u64,
    seq: u64,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    let rec = v.vitals.rec(player).ok_or(Reject::Missing)?;
    if seq == 0 || seq > rec.death_seq {
        return Err(Reject::Invalid("死亡序号尚未发生"));
    }
    if seq < rec.death_seq || !rec.is_dead() || rec.relic_done {
        plans.die = Some(DieNote {
            mode: DieMode::Noop,
            seq,
            relic: None,
        });
        let pin = Pin {
            scope: scope(player),
            rev: v.vitals.rev(player),
        };
        return Ok(Part {
            reads: vec![pin],
            ..blank(mw_mod_vitals::VITALS_ID)
        });
    }
    let core = v.base.player.core(player).ok_or(Reject::Missing)?;
    let mode = match core.mode {
        Mode::Creative => DieMode::Creative,
        Mode::Survival => DieMode::Survival,
    };
    let intent = VitalsIntent {
        player,
        expect_rev: None,
        op: VitalsOp::MarkRelic { seq },
    };
    let checked = VitalsDomain::check(v.vitals, &intent)?;
    plans.vitals.push(checked.plan.clone());
    plans.die = Some(DieNote {
        mode,
        seq,
        relic: None,
    });
    Ok(Part::of::<VitalsDomain>(&checked))
}

fn mode(plans: &LifePlans) -> DieMode {
    plans.die.as_ref().map_or(DieMode::Noop, |d| d.mode)
}

pub(crate) fn check_player(
    v: &LifeViews<'_>,
    player: u64,
    plans: &mut LifePlans,
) -> Result<Part, Reject> {
    if mode(plans) != DieMode::Survival {
        return Ok(blank(PLAYER));
    }
    let Some(relic) = relic::plan(v, player)? else {
        return Ok(blank(PLAYER));
    };
    let ops = relic
        .moved
        .iter()
        .map(|(key, count)| {
            let take = Op::Take {
                key: key.clone(),
                count: *count,
            };
            (take, Book::Transfer)
        })
        .collect();
    let part = player_part(&v.base, player, ops, &mut plans.base)?;
    if let Some(note) = plans.die.as_mut() {
        note.relic = Some(relic);
    }
    Ok(part)
}

pub(crate) fn check_terrain(v: &LifeViews<'_>, plans: &mut LifePlans) -> Result<Part, Reject> {
    let Some(relic) = plans.relic().cloned() else {
        return Ok(blank(TERRAIN));
    };
    let intent = TerrainIntent::Place {
        pos: relic.pos,
        block: relic.block,
        expect: None,
    };
    let checked = TerrainDomain::check(v.base.terrain, &intent)?;
    plans.base.terrain = Some(checked.plan.clone());
    Ok(Part::of::<TerrainDomain>(&checked))
}

pub(crate) fn check_containers(v: &LifeViews<'_>, plans: &mut LifePlans) -> Result<Part, Reject> {
    let Some(relic) = plans.relic().cloned() else {
        return Ok(blank(CONTAINERS));
    };
    let create = BoxIntent::Create {
        pos: relic.pos,
        kind: Kind::Relic,
        slots: relic.slots,
    };
    let checked = ContainersDomain::check(v.base.containers, &create)?;
    let mut part = Part::of::<ContainersDomain>(&checked);
    plans.boxes.push(checked.plan);
    // 放入的计划由规划时的试放保证放得下，这里只补账：容器一侧增加。
    for (key, count) in &relic.moved {
        let n = i64::from(*count);
        part.ledger
            .push(key.clone(), Place::Container(relic.pos), n);
    }
    plans.boxes.push(BoxPlan::Put {
        pos: relic.pos,
        stacks: relic.moved,
    });
    Ok(part)
}
