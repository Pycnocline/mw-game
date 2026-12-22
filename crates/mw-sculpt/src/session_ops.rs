//! 雕刻会话扩展方法：基础选区操作与位移类编辑。

use mw_world::BlockId;

use crate::ops;
use crate::ops_move;
use crate::pattern::{Mask, Pattern};
use crate::region::{self, Direction};
use crate::session::SculptSession;
use crate::world_ops::{check_region_size, commit_edits, EditSummary, SculptError, SculptWorld};

impl SculptSession {
    /// 填充选区。
    pub fn exec_set<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = ops::plan_set(r, pattern);
        commit_edits(world, &edits, "set", &mut self.history, self.max_cells)
    }

    /// 按遮罩替换选区内方块。
    pub fn exec_replace<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        from: &Mask,
        to: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = ops::plan_replace(world, r, from, to)?;
        commit_edits(world, &edits, "replace", &mut self.history, self.max_cells)
    }

    /// 生成选区四面竖直墙体。
    pub fn exec_walls<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = ops::plan_walls(r, pattern);
        commit_edits(world, &edits, "walls", &mut self.history, self.max_cells)
    }

    /// 生成选区六个表面。
    pub fn exec_faces<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = ops::plan_faces(r, pattern);
        commit_edits(world, &edits, "faces", &mut self.history, self.max_cells)
    }

    /// 掏空选区内实心体。
    pub fn exec_hollow<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        thickness: u32,
        fill: BlockId,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = ops::plan_hollow(world, r, thickness, fill)?;
        commit_edits(world, &edits, "hollow", &mut self.history, self.max_cells)
    }

    /// 在选区顶面之上铺设一层方块。
    pub fn exec_overlay<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = ops::plan_overlay(world, r, pattern)?;
        commit_edits(world, &edits, "overlay", &mut self.history, self.max_cells)
    }

    /// 在两个角点之间绘制三维线段。
    pub fn exec_line<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let (a, b) = (
            self.pos1.ok_or(SculptError::NoSelection)?,
            self.pos2.ok_or(SculptError::NoSelection)?,
        );
        let edits = ops_move::plan_line(a, b, pattern)?;
        commit_edits(world, &edits, "line", &mut self.history, self.max_cells)
    }

    /// 沿指定方向堆叠复制选区。
    pub fn exec_stack<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        count: u32,
        dir: Direction,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        let edits = ops_move::plan_stack(world, r, count, dir, self.max_cells)?;
        commit_edits(world, &edits, "stack", &mut self.history, self.max_cells)
    }

    /// 沿指定方向平移选区内容并更新选区角点。
    pub fn exec_move<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        dist: i32,
        dir: Direction,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        let edits = ops_move::plan_move(world, r, dist, dir, self.max_cells)?;
        let summary = commit_edits(world, &edits, "move", &mut self.history, self.max_cells)?;
        if dist != 0 {
            let (na, nb) = region::shift(r.min, r.max, dist, dir);
            self.pos1 = Some(na);
            self.pos2 = Some(nb);
        }
        Ok(summary)
    }

    /// 统计当前选区的方块分布。
    pub fn distr<W: SculptWorld + ?Sized>(
        &self,
        world: &W,
    ) -> Result<Vec<(BlockId, usize)>, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        ops::distr(world, r)
    }
}
