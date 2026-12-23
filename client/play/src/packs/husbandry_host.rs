//! 单机宿主对牧场的适配：世界区块、持久生物台账与掉落都经此给 `mw-mod-husbandry`。

use crate::look_extra::LookLine;
use crate::packs::husbandry_data::{
    display_name, ANIMAL_DAIRY_KIND, ANIMAL_FLEECE_KIND, FODDER_ITEM, PEN_FENCE_BLOCK, TROUGH_BLOCK,
};
use crate::PackContext;
use mw_mod_husbandry::host::{Cell, HusbandryHost};
use mw_mod_husbandry::{Pasture, PastureHost, PenPos, Stray};
use mw_runtime::Residency;
use mw_world::{BlockAccess, BlockPos, BlockRegistry};

/// 借用一次包上下文，实现模块要求的宿主接口。
pub(crate) struct CtxHost<'a, 'b>(pub &'a mut PackContext<'b>);

impl PastureHost for CtxHost<'_, '_> {
    fn loaded(&self, pos: PenPos) -> bool {
        self.0
            .world
            .block(BlockPos::new(pos[0], pos[1], pos[2]))
            .is_some()
    }
    fn seed(&self) -> u64 {
        self.0.seed as u64
    }
    fn cell(&self, pos: PenPos) -> Option<Cell> {
        let block = self.0.world.block(BlockPos::new(pos[0], pos[1], pos[2]))?;
        Some(match self.0.registry.def(block).map(|d| d.name.as_str()) {
            Some("base:grass") => Cell::Grass,
            _ if block == mw_world::AIR => Cell::Open,
            _ => Cell::Other,
        })
    }
    fn strays(&self) -> Vec<Stray> {
        self.0
            .actors
            .active()
            .filter_map(|rec| {
                Some(Stray {
                    id: rec.id,
                    species: self.0.actors.kind_name(rec.kind)?.to_owned(),
                    pos_mm: rec.pose.pos_mm,
                })
            })
            .collect()
    }
    fn spawn(&mut self, species: &str, pos_mm: [i32; 3]) -> Option<u64> {
        self.0
            .actors
            .spawn_kind(species, pos_mm, Some(Residency::Persistent))
    }
    fn drop_item(&mut self, at: PenPos, item: &str, n: u32) {
        let _ = self
            .0
            .drop_by_key(BlockPos::new(at[0], at[1], at[2]), item, n);
    }
    fn auto_collect(&self) -> bool {
        self.0.inv.is_some()
    }
}

pub(crate) fn format_look_block(pasture: &Pasture, pos: BlockPos, block_id: &str) -> Vec<LookLine> {
    if block_id == PEN_FENCE_BLOCK {
        return vec![LookLine::detail(crate::i18n::tr("play.husbandry.fence"))];
    }
    if block_id != TROUGH_BLOCK {
        return Vec::new();
    }
    let Some(entry) = pasture.pen([pos.x, pos.y, pos.z]) else {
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
    host: &HusbandryHost,
    actor_id: u64,
    kind_name: &str,
    now_ms: u64,
) -> Vec<LookLine> {
    let Some(label) = display_name(kind_name) else {
        return Vec::new();
    };
    let pasture = host.pasture();
    let mut lines = match pasture
        .pens()
        .values()
        .find(|p| p.actors.contains(&actor_id))
    {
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
    };
    let status = host.animal_status(actor_id, now_ms);
    if let Some(rem) = status.juvenile_remaining_ms {
        let sec = rem.div_ceil(1_000).to_string();
        lines.push(LookLine::detail(crate::i18n::tr_args(
            "play.husbandry.status.juvenile",
            &[("sec", &sec)],
        )));
        return lines;
    }
    if status.in_love {
        lines.push(LookLine::detail(crate::i18n::tr(
            "play.husbandry.status.in_love",
        )));
    }
    let cooldown_line = match kind_name {
        ANIMAL_DAIRY_KIND if status.milk_cooldown_ms > 0 => {
            let sec = status.milk_cooldown_ms.div_ceil(1_000).to_string();
            Some(crate::i18n::tr_args(
                "play.husbandry.status.milk_wait",
                &[("sec", &sec)],
            ))
        }
        ANIMAL_DAIRY_KIND => Some(crate::i18n::tr("play.husbandry.status.milk_ready")),
        ANIMAL_FLEECE_KIND if status.wool_cooldown_ms > 0 => {
            let sec = status.wool_cooldown_ms.div_ceil(1_000).to_string();
            Some(crate::i18n::tr_args(
                "play.husbandry.status.wool_wait",
                &[("sec", &sec)],
            ))
        }
        ANIMAL_FLEECE_KIND => Some(crate::i18n::tr("play.husbandry.status.wool_ready")),
        _ => None,
    };
    if let Some(text) = cooldown_line {
        lines.push(LookLine::detail(text));
    }
    lines
}
