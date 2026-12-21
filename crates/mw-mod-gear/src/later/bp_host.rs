//! 蓝图扫描、投影状态与材料清单：读宿主的真实世界与库存。

use super::bp::{book_err, projected};
use crate::host::{
    BlueprintHost, Cell, MaterialLine, MaterialReport, ProjectedCell, ProjectionState,
    ProjectionTally, SCAN_CELL_CAP,
};
use crate::system::GearSystem;
use mw_gear::tools_blueprint_projection_later::{
    material_rows, purchase_list, shortfall, status_of, CellStatus, SaveMode, Selection,
};

fn state_of(s: CellStatus) -> ProjectionState {
    match s {
        CellStatus::Correct => ProjectionState::Correct,
        CellStatus::Missing => ProjectionState::Missing,
        CellStatus::Wrong => ProjectionState::Wrong,
    }
}

fn pairs(m: std::collections::BTreeMap<String, u32>) -> Vec<(String, u32)> {
    m.into_iter().collect()
}

impl GearSystem {
    /// 扫描两个标记之间的方块存入蓝图册。选区含未加载区块或超过 [`SCAN_CELL_CAP`] 格时拒绝。
    pub fn bp_scan(
        &mut self,
        name: &str,
        author: &str,
        overwrite: bool,
        corners: [Cell; 2],
        host: &dyn BlueprintHost,
    ) -> Result<(), String> {
        let sel = Selection::from_markers(corners[0], corners[1]);
        if sel.size().iter().map(|&v| u64::from(v)).product::<u64>() > SCAN_CELL_CAP {
            return Err("选区超过单张蓝图的格数上限".into());
        }
        let (lo, hi) = (sel.min, sel.max);
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    if host.cell([x, y, z]) == crate::host::CellRead::Unloaded {
                        return Err("选区含未加载的区块".into());
                    }
                }
            }
        }
        let bp = sel.scan(name, author, |p| host.cell(p).block());
        let mode = if overwrite {
            SaveMode::Overwrite
        } else {
            SaveMode::SaveAs
        };
        self.later.bp.book.save(bp, mode).map_err(book_err)?;
        self.dirty = true;
        Ok(())
    }

    /// 当前投影的每一格：相对世界的状态与当前显示档下是否显示；没有加载投影时报错。
    pub fn bp_projection(&self, host: &dyn BlueprintHost) -> Result<Vec<ProjectedCell>, String> {
        let b = &self.later.bp;
        Ok(projected(b)?
            .into_iter()
            .map(|c| {
                let st = status_of(&c.block, host.cell(c.pos).block().map(|v| v.0).as_deref());
                ProjectedCell {
                    shown: b.view.shows(c.layer, st),
                    state: state_of(st),
                    pos: c.pos,
                    block: c.block,
                    facing: c.facing,
                    layer: c.layer,
                }
            })
            .collect())
    }

    /// 投影状态汇总。
    pub fn bp_status(&self, host: &dyn BlueprintHost) -> Result<ProjectionTally, String> {
        let mut t = ProjectionTally::default();
        for c in self.bp_projection(host)? {
            t.total += 1;
            t.shown += u32::from(c.shown);
            t.missing += u32::from(c.state == ProjectionState::Missing);
            t.wrong += u32::from(c.state == ProjectionState::Wrong);
        }
        Ok(t)
    }

    /// 材料清单：需要、已放置、背包与仓库里有多少，以及采购缺口与世界缺口。
    pub fn bp_materials(&self, host: &dyn BlueprintHost) -> Result<MaterialReport, String> {
        let cells = projected(&self.later.bp)?;
        let world = |p: Cell| host.cell(p).block().map(|v| v.0);
        let rows = material_rows(&cells, world, &host.backpack(), &host.warehouse());
        Ok(MaterialReport {
            buy: purchase_list(&rows),
            short: pairs(shortfall(&cells, world)),
            rows: rows
                .into_iter()
                .map(|r| MaterialLine {
                    block: r.block,
                    need: r.need,
                    placed: r.placed,
                    in_backpack: r.in_backpack,
                    in_warehouse: r.in_warehouse,
                })
                .collect(),
        })
    }
}
