//! 采石机下挖：只挖天然地表和矿石，别人搭的东西原样留着。

use super::Conveyor;
use mw_logistics::quarry::{offset, DIG_MS};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World, AIR};
use std::collections::BTreeMap;

/// （方块名，挖出的物品键）。石头挖出圆石，与手挖一致。
const GROUND: [(&str, &str); 14] = [
    ("base:stone", "cobble"),
    ("base:deep_stone", "deep_stone"),
    ("base:limestone", "limestone"),
    ("base:dirt", "dirt"),
    ("base:grass", "dirt"),
    ("base:sand", "sand"),
    ("base:gravel", "gravel"),
    ("base:ore_coal", "coal"),
    ("base:ore_copper", "copper_ore"),
    ("base:ore_iron", "iron_ore"),
    ("base:ore_tin", "tin_ore"),
    ("base:ore_zinc", "zinc_ore"),
    ("base:ore_nickel", "nickel_ore"),
    ("base:ore_quartz", "quartz"),
];
/// 一次最多跳过几格空气或挖不动的，免得空洞里一口气扫完整列。
const SKIPS: u32 = 25;

pub(super) fn ground(registry: &dyn BlockRegistry) -> BTreeMap<BlockId, &'static str> {
    GROUND
        .iter()
        .filter_map(|&(block, item)| Some((registry.lookup(block)?, item)))
        .collect()
}

impl Conveyor {
    /// 到点的采石机各挖一格：货进它手里，返回要改成空气的格子。手里还有货就等着；
    /// 要挖的区块没载入就停在那一格。
    pub fn dig(
        &mut self,
        world: &World,
        now_ms: u64,
        item: impl Fn(&str) -> Option<u32>,
    ) -> Vec<(BlockPos, BlockId)> {
        let mut edits = Vec::new();
        let mut set = self.shared.write().unwrap_or_else(|e| e.into_inner());
        let set = &mut *set;
        for (&pos, cell) in set.cells.iter_mut().filter(|(_, c)| c.digs) {
            if !set.moving.contains(&pos) || cell.slots[0].is_some() {
                set.due.remove(&pos);
                continue;
            }
            let due = set.due.entry(pos).or_insert(now_ms + DIG_MS);
            if now_ms < *due {
                continue;
            }
            for _ in 0..SKIPS {
                let Some(target) = offset(cell.dug).map(|o| pos.offset(o)) else {
                    break;
                };
                let Some(block) = world.block(target) else {
                    break;
                };
                cell.dug += 1;
                let found = self.ground.get(&block).and_then(|&key| item(key));
                if let Some(found) = found {
                    cell.slots[0] = Some(found);
                    edits.push((target, AIR));
                    break;
                }
            }
            *due = now_ms + DIG_MS;
        }
        edits
    }
}
