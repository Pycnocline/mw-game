//! 蓝图和长方体清单互转：美术在游戏里搭好就能导出，清单也能读进来照着放。

use super::blueprint_api::{cell_count, MAX_BLUEPRINT_CELLS};
use crate::game::VoxelGame;
use crate::i18n::{tr, tr_args};
use mw_gear::tools_blueprint_later::Selection;
use mw_world::{boxlist, BlockPos, BlockRegistry};
use std::collections::BTreeMap;

impl VoxelGame {
    /// 两角之间的方块写成长方体清单，x 以中线为原点，y、z 从 0 起。机器设置不带。
    pub fn export_boxlist(&mut self, a: [i32; 3], b: [i32; 3]) -> Result<String, String> {
        let at = |[x, y, z]: [i32; 3]| BlockPos::new(x, y, z);
        if cell_count(at(a), at(b)) > MAX_BLUEPRINT_CELLS {
            return Err(tr("play.build.too_big"));
        }
        let bp = self
            .blueprint_copy(at(a), at(b))
            .ok_or_else(|| tr("play.build.empty"))?;
        let [sx, sy, sz] = bp.size;
        let cells =
            (0..sy).flat_map(|y| (0..sz).flat_map(move |z| (0..sx).map(move |x| [x, y, z])));
        Ok(boxlist::write(cells.filter_map(|p| {
            let [x, y, z] = p.map(|n| n as i32);
            Some(([x - sx as i32 / 2, y, z], bp.block_at(p)?))
        })))
    }

    /// 把清单读进蓝图，之后用蓝图工具照着放。游戏里没有的键跳过并在提示里报数。
    pub fn import_boxlist(&mut self, text: &str) -> Result<String, String> {
        let mut cells = BTreeMap::new();
        let mut skipped = 0usize;
        for cell in boxlist::parse(text)? {
            match self.registry.lookup(cell.key) {
                Some(_) => drop(cells.insert(cell.at, cell.key)),
                None => skipped += 1,
            }
        }
        let first = *cells.keys().next().ok_or_else(|| tr("play.build.empty"))?;
        let (min, max) = cells.keys().fold((first, first), |(low, high), p| {
            (
                [0, 1, 2].map(|i| low[i].min(p[i])),
                [0, 1, 2].map(|i| high[i].max(p[i])),
            )
        });
        let volume = [0, 1, 2]
            .map(|i| (i64::from(max[i]) - i64::from(min[i]) + 1) as u64)
            .into_iter()
            .fold(1u64, u64::saturating_mul);
        if volume > MAX_BLUEPRINT_CELLS {
            return Err(tr("play.build.too_big"));
        }
        let area = Selection::from_markers(min, max);
        let bp = area.scan("", "", |p| cells.get(&p).map(|k| (k.to_string(), 0)));
        self.build.blueprint = Some(bp);
        Ok(tr_args(
            "play.build.imported",
            &[
                ("count", &cells.len().to_string()),
                ("skipped", &skipped.to_string()),
            ],
        ))
    }
}
