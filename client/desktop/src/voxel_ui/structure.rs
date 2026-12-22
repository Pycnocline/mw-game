//! 未成形多方块控制器的搭建清单：缺什么、各几个、缺在哪一层哪一格。

use super::{title, VoxelUi};
use mw_play::{PlanCell, VoxelGame};
use mw_ui::i18n::{tr, tr_args};
use mw_ui::machine::Tone;
use mw_ui::site_diagram::{Layer, Mark};
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

fn block_name(game: &VoxelGame, block: BlockId) -> String {
    if let Some(item) = game.bindings().item_of(block) {
        return mw_ui::i18n::item_def_name(game.items().get(item));
    }
    game.registry()
        .def(block)
        .map_or_else(String::new, |d| d.name.clone())
}

/// 超过这么多格的巨构不画逐层图（画出来比屏幕高几百倍），只列缺得最多的几样。
const DIAGRAM_LIMIT: usize = 4096;
/// 巨构清单最多列几种方块。
const HUGE_ROWS: usize = 10;

/// 按高度分层；各层用同一个水平范围，上下对得齐。
fn layers(cells: &[PlanCell], controller: BlockPos) -> Vec<Layer> {
    let xs = cells.iter().map(|c| c.pos.x);
    let zs = cells.iter().map(|c| c.pos.z);
    let (Some(x0), Some(x1)) = (xs.clone().min(), xs.max()) else {
        return Vec::new();
    };
    let (Some(z0), Some(z1)) = (zs.clone().min(), zs.max()) else {
        return Vec::new();
    };
    let mut by_y: BTreeMap<i32, Vec<(u32, u32, Mark)>> = BTreeMap::new();
    for c in cells {
        let mark = match (c.pos == controller, c.ok, c.found) {
            (true, ..) => Mark::Controller,
            (_, true, _) => Mark::Present,
            (_, false, Some(b)) if b != mw_world::AIR => Mark::Wrong,
            _ => Mark::Missing,
        };
        let at = ((c.pos.x - x0) as u32, (c.pos.z - z0) as u32, mark);
        by_y.entry(c.pos.y).or_default().push(at);
    }
    by_y.into_values()
        .enumerate()
        .map(|(i, cells)| Layer {
            label: tr_args("desk.vui.structure.layer", &[("n", &(i + 1).to_string())]),
            width: (x1 - x0 + 1) as u32,
            depth: (z1 - z0 + 1) as u32,
            cells,
        })
        .collect()
}

impl VoxelUi {
    /// 那里是未成形的控制器时开搭建清单。
    pub(super) fn open_structure(&mut self, game: &VoxelGame, pos: BlockPos) -> bool {
        let Some(cells) = game.structure_plan(pos) else {
            return false;
        };
        let mut need: BTreeMap<String, u32> = BTreeMap::new();
        let mut wrong = 0u32;
        for c in cells.iter().filter(|c| !c.ok) {
            if let Some(&first) = c.expected.first() {
                *need.entry(block_name(game, first)).or_default() += 1;
            }
            wrong += u32::from(c.found.is_some_and(|b| b != mw_world::AIR));
        }
        let total: u32 = need.values().sum();
        let mut rows = vec![tr_args(
            "desk.vui.structure.missing",
            &[("n", &total.to_string())],
        )];
        let mut tones = vec![Tone::Blocked];
        let huge = cells.len() > DIAGRAM_LIMIT;
        let mut need: Vec<(String, u32)> = need.into_iter().collect();
        if huge {
            need.sort_by(|a, b| b.1.cmp(&a.1));
            need.truncate(HUGE_ROWS);
        }
        for (name, n) in &need {
            let n = n.to_string();
            let args = [("item", name.as_str()), ("n", n.as_str())];
            rows.push(tr_args("desk.vui.structure.need", &args));
            tones.push(Tone::Quiet);
        }
        if wrong > 0 {
            let n = wrong.to_string();
            rows.push(tr_args("desk.vui.structure.wrong", &[("n", &n)]));
            tones.push(Tone::Waiting);
        }
        if !huge {
            rows.push(tr("desk.vui.structure.legend"));
            tones.push(Tone::Quiet);
        }
        let name = title(game, pos);
        self.site_at = None;
        self.ui.ui.open_site(name, rows, Vec::new());
        self.ui.ui.mark_site_rows(tones);
        if !huge {
            self.ui.ui.show_site_layers(layers(&cells, pos));
        }
        self.ui.notify(mw_ui::UiAction::Opened);
        true
    }
}
