//! 窑与冶炼炉的外观：成形待机换 `_ready`，炉里有批次在跑换 `_lit`，不成形换回本名（见 `mw_world::glow`）。
//!
//! 换外观的有窑控制器、冶炼控制器与炉膛节。站点不改世界，只说“哪一格该是哪个方块”，由宿主写进世界；
//! 写入产生的换外观事件算同一台设备，不拆炉（见 `Factory::is_look_swap`）。

use super::ThermalSite;
use mw_structure::Formed;
use mw_world::glow::{glow_of, Glow};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World};
use std::collections::{BTreeMap, BTreeSet};

/// 运转停下后外观还亮这么久（游戏毫秒），免得一批一批之间闪烁。
const LIT_HOLD_MS: u64 = 3000;

/// 有发光变体的炉部件（方块名），本名、`_ready`、`_lit` 三个都登记了才算。
const PARTS: [&str; 9] = [
    "base:kiln_ctrl",
    "base:smelter_chamber",
    "base:smelter_controller_t1",
    "base:smelter_controller_t2",
    "base:smelter_controller_t3",
    "base:smelter_controller_t4",
    "base:smelter_controller_t5",
    "base:smelter_controller_t6",
    "base:smelter_controller_t7",
];

/// 每种外观对应的三联，以及上次换了外观、还没换回的格子。
pub(super) struct Looks {
    glows: BTreeMap<BlockId, Glow>,
    dressed: BTreeSet<BlockPos>,
}

impl Looks {
    pub(super) fn new(blocks: &dyn BlockRegistry) -> Self {
        let mut glows = BTreeMap::new();
        for name in PARTS {
            if let Some(g) = glow_of(blocks, name) {
                glows.extend([(g.base, g), (g.ready, g), (g.lit, g)]);
            }
        }
        Self {
            glows,
            dressed: BTreeSet::new(),
        }
    }
}

impl ThermalSite {
    /// 炉部件该换的外观（位置，方块编号）。`formed` 给出控制器当前成形的结构，`now_ms` 是工厂的游戏毫秒。
    pub fn take_appearance_edits(
        &mut self,
        world: &World,
        now_ms: u64,
        formed: impl Fn(BlockPos) -> Option<Formed>,
    ) -> Vec<(BlockPos, BlockId)> {
        let mut out = Vec::new();
        let mut covered = BTreeSet::new();
        let mut rows = self.loads.0.write().unwrap_or_else(|e| e.into_inner());
        for (&pos, h) in rows.iter_mut() {
            let Some(info) = formed(pos) else {
                continue;
            };
            if h.furnace.running() > 0 {
                h.lit_until = now_ms + LIT_HOLD_MS;
            }
            let lit = now_ms < h.lit_until;
            for cell in std::iter::once(pos).chain(info.cells.iter().copied()) {
                if !covered.insert(cell) {
                    continue;
                }
                let Some(g) = world.block(cell).and_then(|b| self.looks.glows.get(&b)) else {
                    continue;
                };
                let want = if lit { g.lit } else { g.ready };
                if world.block(cell) != Some(want) {
                    out.push((cell, want));
                    self.looks.dressed.insert(cell);
                }
            }
        }
        for &pos in &self.looks.dressed.clone() {
            if covered.contains(&pos) {
                continue;
            }
            let Some(block) = world.block(pos) else {
                continue;
            };
            match self.looks.glows.get(&block) {
                Some(g) if g.base != block => out.push((pos, g.base)),
                _ => {
                    self.looks.dressed.remove(&pos);
                }
            }
        }
        out
    }
}
