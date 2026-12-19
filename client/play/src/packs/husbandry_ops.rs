//! 畜牧玩法包的生物绑定、推进、繁殖与准星信息格式化辅助。

use crate::look_extra::LookLine;
use crate::packs::husbandry_data::{
    display_name, kind_of_species, species_of_kind, FODDER_ITEM, PEN_BIND_RADIUS_MM,
    PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
use crate::packs::husbandry_save::PenEntry;
use crate::PackContext;
use mw_genome::Capacity;
use mw_husbandry::{AnimalDef, PenEvent};
use mw_runtime::Residency;
use mw_world::{BlockAccess, BlockPos};
use std::collections::BTreeMap;

pub(crate) fn dist_sq_mm(trough: BlockPos, pos_mm: [i32; 3]) -> i64 {
    let tx = i64::from(trough.x) * 1_000 + 500;
    let ty = i64::from(trough.y) * 1_000;
    let tz = i64::from(trough.z) * 1_000 + 500;
    let dx = i64::from(pos_mm[0]) - tx;
    let dy = i64::from(pos_mm[1]) - ty;
    let dz = i64::from(pos_mm[2]) - tz;
    dx * dx + dy * dy + dz * dz
}

pub(crate) fn bind_nearby_actors(pens: &mut BTreeMap<BlockPos, PenEntry>, ctx: &PackContext<'_>) {
    let unbound: Vec<(u64, u16, [i32; 3])> = ctx
        .actors
        .active()
        .filter_map(|rec| {
            if pens.values().any(|p| p.actors.contains(&rec.id)) {
                return None;
            }
            let kind = ctx.actors.kind_name(rec.kind)?;
            let species = species_of_kind(kind)?;
            Some((rec.id, species, rec.pose.pos_mm))
        })
        .collect();
    let max_sq = PEN_BIND_RADIUS_MM * PEN_BIND_RADIUS_MM;
    for (actor_id, species, pos_mm) in unbound {
        let best = pens
            .iter()
            .filter(|(pos, entry)| {
                ctx.world.block(**pos).is_some()
                    && entry.pen.occupied() < entry.pen.capacity()
                    && dist_sq_mm(**pos, pos_mm) <= max_sq
            })
            .min_by_key(|(pos, _)| dist_sq_mm(**pos, pos_mm))
            .map(|(pos, _)| *pos);
        if let Some(trough_pos) = best {
            if let Some(entry) = pens.get_mut(&trough_pos) {
                if entry.pen.add_adult(species, ctx.now_ms).is_ok() {
                    entry.actors.insert(actor_id);
                }
            }
        }
    }
}

pub(crate) fn advance_pen(
    defs: &[AnimalDef],
    trough_pos: BlockPos,
    entry: &mut PenEntry,
    ctx: &mut PackContext<'_>,
) {
    let events = entry.pen.advance_to(
        ctx.now_ms,
        defs,
        &mut entry.trough,
        100,
        &Capacity(u32::MAX),
    );
    let above = trough_pos.offset([0, 1, 0]);
    for ev in events {
        match ev {
            PenEvent::Produced { item, n, .. } => {
                *entry.produced.entry(item).or_default() += n;
            }
            PenEvent::Born { species, .. } => {
                if let Some(kind) = kind_of_species(species) {
                    let spawn_mm = [
                        trough_pos.x * 1_000 + 1_500,
                        trough_pos.y * 1_000,
                        trough_pos.z * 1_000 + 500,
                    ];
                    if let Some(id) =
                        ctx.actors
                            .spawn_kind(kind, spawn_mm, Some(Residency::Persistent))
                    {
                        entry.actors.insert(id);
                    }
                }
            }
            PenEvent::Paused { .. } | PenEvent::Matured { .. } => {}
        }
    }
    if ctx.inv.is_some() && !entry.produced.is_empty() {
        let taken = std::mem::take(&mut entry.produced);
        for (item, n) in taken {
            let _ = ctx.drop_by_key(above, &item, n);
        }
    }
}

pub(crate) fn try_breed(defs: &[AnimalDef], entry: &mut PenEntry, now_ms: u64) -> bool {
    let mut started = false;
    for species in 0..defs.len() as u16 {
        if entry
            .pen
            .start_breeding(species, now_ms, defs, &mut entry.trough)
            .is_ok()
        {
            started = true;
        }
    }
    started
}

pub(crate) fn format_look_block(
    pens: &BTreeMap<BlockPos, PenEntry>,
    pos: BlockPos,
    block_id: &str,
) -> Vec<LookLine> {
    if block_id == PEN_FENCE_BLOCK {
        return vec![LookLine::detail(crate::i18n::tr("play.husbandry.fence"))];
    }
    if block_id != TROUGH_BLOCK {
        return Vec::new();
    }
    let Some(entry) = pens.get(&pos) else {
        return vec![LookLine::brief(crate::i18n::tr(
            "play.husbandry.empty_trough",
        ))];
    };
    let fodder = entry.trough.0.get(FODDER_ITEM).copied().unwrap_or(0);
    let prod: u32 = entry.produced.values().sum();
    let (used_s, cap_s) = (
        entry.pen.occupied().to_string(),
        entry.pen.capacity().to_string(),
    );
    let (fodder_s, prod_s) = (fodder.to_string(), prod.to_string());
    vec![
        LookLine::brief(crate::i18n::tr_args(
            "play.husbandry.pen",
            &[("used", &used_s), ("cap", &cap_s)],
        )),
        LookLine::brief(crate::i18n::tr_args(
            "play.husbandry.fodder",
            &[("count", &fodder_s)],
        )),
        LookLine::detail(crate::i18n::tr_args(
            "play.husbandry.produced",
            &[("count", &prod_s)],
        )),
    ]
}

pub(crate) fn format_look_actor(
    pens: &BTreeMap<BlockPos, PenEntry>,
    actor_id: u64,
    kind_name: &str,
) -> Vec<LookLine> {
    let Some(label) = display_name(kind_name) else {
        return Vec::new();
    };
    match pens.values().find(|p| p.actors.contains(&actor_id)) {
        Some(entry) => {
            let fodder = entry
                .trough
                .0
                .get(FODDER_ITEM)
                .copied()
                .unwrap_or(0)
                .to_string();
            vec![LookLine::brief(crate::i18n::tr_args(
                "play.husbandry.in_pen",
                &[("label", &label), ("fodder", &fodder)],
            ))]
        }
        None => vec![LookLine::brief(crate::i18n::tr_args(
            "play.husbandry.free",
            &[("label", &label)],
        ))],
    }
}
