//! 雕刻会话扩展方法：剪贴板、几何图形、地形雕刻与笔刷执行。

use mw_world::{BlockId, BlockPos, AIR};

use crate::clipboard::Clipboard;
use crate::ops;
use crate::pattern::Pattern;
use crate::region::{Direction, Region};
use crate::session::{BrushKind, SculptSession};
use crate::shapes;
use crate::terrain;
use crate::world_ops::{
    check_region_size, commit_edits, EditSummary, SculptError, SculptWorld, MAX_RADIUS,
    MAX_SMOOTH_ITERATIONS,
};

impl SculptSession {
    /// 复制选区至剪贴板。
    pub fn exec_copy<W: SculptWorld + ?Sized>(
        &mut self,
        world: &W,
        anchor: BlockPos,
    ) -> Result<usize, SculptError> {
        let r = self.require_region()?;
        let clip = Clipboard::copy(world, r, anchor, self.max_cells)?;
        let count = clip.cells.len();
        self.clipboard = Some(clip);
        Ok(count)
    }

    /// 复制选区至剪贴板并将原区域清空为空气。
    ///
    /// 带外部状态或被宿主拒写而未从世界移除的方块，在剪贴板中同步置为空气，
    /// 避免后续 `paste` 触发 `StatefulBlock` 错误。
    pub fn exec_cut<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        anchor: BlockPos,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        let mut clip = Clipboard::copy(world, r, anchor, self.max_cells)?;
        for (pos, cell) in r.iter_cells().zip(clip.cells.iter_mut()) {
            if world.is_stateful(*cell) || !world.may_edit(pos) {
                *cell = AIR;
            }
        }
        let edits = ops::plan_set(r, &Pattern::single(AIR));
        let summary = commit_edits(world, &edits, "cut", &mut self.history, self.max_cells)?;
        self.clipboard = Some(clip);
        Ok(summary)
    }

    /// 将剪贴板粘贴至 `anchor`。
    pub fn exec_paste<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        anchor: BlockPos,
        ignore_air: bool,
    ) -> Result<EditSummary, SculptError> {
        let clip = self.clipboard.as_ref().ok_or(SculptError::NoClipboard)?;
        let edits = clip.plan_paste(anchor, ignore_air);
        commit_edits(world, &edits, "paste", &mut self.history, self.max_cells)
    }

    /// 绕 Y 轴顺时针旋转剪贴板。
    pub fn exec_rotate(&mut self, quarters: u8) -> Result<(), SculptError> {
        self.clipboard
            .as_mut()
            .ok_or(SculptError::NoClipboard)?
            .rotate_y(quarters);
        Ok(())
    }

    /// 沿给定方向轴翻转剪贴板。
    pub fn exec_flip(&mut self, dir: Direction) -> Result<(), SculptError> {
        self.clipboard
            .as_mut()
            .ok_or(SculptError::NoClipboard)?
            .flip(dir);
        Ok(())
    }

    /// 在 `center` 生成球或椭球。
    #[allow(clippy::too_many_arguments)]
    pub fn exec_sphere<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        center: BlockPos,
        rx: u32,
        ry: u32,
        rz: u32,
        hollow: bool,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let edits = shapes::plan_sphere(center, rx, ry, rz, hollow, pattern, self.max_cells)?;
        commit_edits(world, &edits, "sphere", &mut self.history, self.max_cells)
    }

    /// 在 `center` 生成柱或椭圆柱。
    #[allow(clippy::too_many_arguments)]
    pub fn exec_cyl<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        center: BlockPos,
        rx: u32,
        rz: u32,
        height: u32,
        hollow: bool,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let edits = shapes::plan_cylinder(center, rx, rz, height, hollow, pattern, self.max_cells)?;
        commit_edits(world, &edits, "cyl", &mut self.history, self.max_cells)
    }

    /// 在 `center` 生成金字塔。
    pub fn exec_pyramid<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        center: BlockPos,
        size: u32,
        hollow: bool,
        pattern: &Pattern,
    ) -> Result<EditSummary, SculptError> {
        let edits = shapes::plan_pyramid(center, size, hollow, pattern, self.max_cells)?;
        commit_edits(world, &edits, "pyramid", &mut self.history, self.max_cells)
    }

    /// 平滑选区地形。
    pub fn exec_smooth<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        iterations: u32,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = terrain::plan_smooth(world, r, iterations)?;
        commit_edits(world, &edits, "smooth", &mut self.history, self.max_cells)
    }

    /// 自然化重铺选区表层。
    pub fn exec_naturalize<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        top: BlockId,
        sub: BlockId,
        deep: BlockId,
    ) -> Result<EditSummary, SculptError> {
        let r = self.require_region()?;
        check_region_size(r, self.max_cells)?;
        let edits = terrain::plan_naturalize(world, r, top, sub, deep)?;
        commit_edits(
            world,
            &edits,
            "naturalize",
            &mut self.history,
            self.max_cells,
        )
    }

    /// 清除球形范围内的液体。
    pub fn exec_drain<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        center: BlockPos,
        radius: u32,
    ) -> Result<EditSummary, SculptError> {
        let edits = terrain::plan_drain(world, center, radius)?;
        commit_edits(world, &edits, "drain", &mut self.history, self.max_cells)
    }

    /// 在 `center` 施放当前绑定的笔刷。
    pub fn exec_brush<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        center: BlockPos,
    ) -> Result<EditSummary, SculptError> {
        let brush = self
            .brush
            .clone()
            .ok_or_else(|| SculptError::InvalidParam("no brush bound".into()))?;
        match brush {
            BrushKind::Sphere { pattern, radius } => {
                self.exec_sphere(world, center, radius, radius, radius, false, &pattern)
            }
            BrushKind::Cylinder {
                pattern,
                radius,
                height,
            } => self.exec_cyl(world, center, radius, radius, height, false, &pattern),
            BrushKind::Smooth { radius, iterations } => {
                if radius > MAX_RADIUS {
                    return Err(SculptError::InvalidParam(format!(
                        "smooth brush radius exceeds max {MAX_RADIUS}"
                    )));
                }
                if iterations > MAX_SMOOTH_ITERATIONS {
                    return Err(SculptError::InvalidParam(format!(
                        "smooth iterations exceed max {MAX_SMOOTH_ITERATIONS}"
                    )));
                }
                let r = radius as i32;
                let region =
                    Region::from_corners(center.offset([-r, -r, -r]), center.offset([r, r, r]));
                check_region_size(region, self.max_cells)?;
                let edits = terrain::plan_smooth(world, region, iterations)?;
                commit_edits(
                    world,
                    &edits,
                    "brush:smooth",
                    &mut self.history,
                    self.max_cells,
                )
            }
        }
    }
}
