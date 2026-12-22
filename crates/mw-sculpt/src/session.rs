//! 雕刻会话：维护选区、剪贴板、历史栈、选区工具与笔刷状态，并提供统一执行入口。

use mw_world::BlockPos;

use crate::clipboard::Clipboard;
use crate::history::History;
use crate::pattern::Pattern;
use crate::region::{self, Direction, Region};
use crate::world_ops::{SculptError, MAX_EDIT_CELLS};

/// 绑定在会话上的笔刷类型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BrushKind {
    /// 球形填充笔刷。
    Sphere {
        /// 填充模式。
        pattern: Pattern,
        /// 半径。
        radius: u32,
    },
    /// 竖直圆柱笔刷。
    Cylinder {
        /// 填充模式。
        pattern: Pattern,
        /// 水平半径。
        radius: u32,
        /// 高度。
        height: u32,
    },
    /// 地形平滑笔刷。
    Smooth {
        /// 作用半径。
        radius: u32,
        /// 平滑迭代次数。
        iterations: u32,
    },
}

/// 单名玩家或测试驱动的体素雕刻会话。
#[derive(Clone, Debug)]
pub struct SculptSession {
    pub(crate) pos1: Option<BlockPos>,
    pub(crate) pos2: Option<BlockPos>,
    pub(crate) clipboard: Option<Clipboard>,
    pub(crate) history: History,
    wand_active: bool,
    pub(crate) brush: Option<BrushKind>,
    pub(crate) max_cells: usize,
}

impl Default for SculptSession {
    fn default() -> Self {
        Self::new()
    }
}

impl SculptSession {
    /// 使用默认格数与历史深度上限创建会话。
    pub fn new() -> Self {
        Self::with_max_cells(MAX_EDIT_CELLS)
    }

    /// 使用自定义单次编辑最大格数创建会话。
    pub fn with_max_cells(max_cells: usize) -> Self {
        Self {
            pos1: None,
            pos2: None,
            clipboard: None,
            history: History::default(),
            wand_active: false,
            brush: None,
            max_cells,
        }
    }

    /// 第一个角点。
    pub fn pos1(&self) -> Option<BlockPos> {
        self.pos1
    }

    /// 第二个角点。
    pub fn pos2(&self) -> Option<BlockPos> {
        self.pos2
    }

    /// 设置第一个角点。
    pub fn set_pos1(&mut self, pos: BlockPos) {
        self.pos1 = Some(pos);
    }

    /// 设置第二个角点。
    pub fn set_pos2(&mut self, pos: BlockPos) {
        self.pos2 = Some(pos);
    }

    /// 获取规范化选区；任一角点缺失时返回 `None`。
    pub fn region(&self) -> Option<Region> {
        Some(Region::from_corners(self.pos1?, self.pos2?))
    }

    /// 清空选区角点。
    pub fn clear_selection(&mut self) {
        self.pos1 = None;
        self.pos2 = None;
    }

    /// 清空撤销与重做历史。
    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    /// 选区权杖是否启用。
    pub fn wand_active(&self) -> bool {
        self.wand_active
    }

    /// 设置选区权杖开关。
    pub fn set_wand(&mut self, active: bool) {
        self.wand_active = active;
    }

    /// 当前绑定的笔刷。
    pub fn brush(&self) -> Option<&BrushKind> {
        self.brush.as_ref()
    }

    /// 设置或解绑笔刷。
    pub fn set_brush(&mut self, brush: Option<BrushKind>) {
        self.brush = brush;
    }

    /// 只读访问剪贴板。
    pub fn clipboard(&self) -> Option<&Clipboard> {
        self.clipboard.as_ref()
    }

    /// 当前可撤销步数。
    pub fn undo_len(&self) -> usize {
        self.history.undo_len()
    }

    /// 当前可重做步数。
    pub fn redo_len(&self) -> usize {
        self.history.redo_len()
    }

    pub(crate) fn require_region(&self) -> Result<Region, SculptError> {
        self.region().ok_or(SculptError::NoSelection)
    }

    fn apply_transform(
        &mut self,
        f: impl FnOnce(BlockPos, BlockPos) -> (BlockPos, BlockPos),
    ) -> Result<Region, SculptError> {
        let (a, b) = (
            self.pos1.ok_or(SculptError::NoSelection)?,
            self.pos2.ok_or(SculptError::NoSelection)?,
        );
        let (na, nb) = f(a, b);
        self.pos1 = Some(na);
        self.pos2 = Some(nb);
        Ok(Region::from_corners(na, nb))
    }

    /// 沿指定方向外扩选区。
    pub fn expand(&mut self, amount: i32, dir: Direction) -> Result<Region, SculptError> {
        self.apply_transform(|a, b| region::expand(a, b, amount, dir))
    }

    /// 收缩选区。
    pub fn contract(&mut self, amount: i32, dir: Direction) -> Result<Region, SculptError> {
        self.apply_transform(|a, b| region::contract(a, b, amount, dir))
    }

    /// 平移选区。
    pub fn shift(&mut self, amount: i32, dir: Direction) -> Result<Region, SculptError> {
        self.apply_transform(|a, b| region::shift(a, b, amount, dir))
    }

    /// 各轴向内收缩选区。
    pub fn inset(&mut self, amount: i32, horiz_only: bool) -> Result<Region, SculptError> {
        self.apply_transform(|a, b| region::inset(a, b, amount, horiz_only))
    }

    /// 各轴向外扩张选区。
    pub fn outset(&mut self, amount: i32, horiz_only: bool) -> Result<Region, SculptError> {
        self.apply_transform(|a, b| region::outset(a, b, amount, horiz_only))
    }
}
