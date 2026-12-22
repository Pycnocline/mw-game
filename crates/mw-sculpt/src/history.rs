//! 有限深度的编辑历史栈，支持撤销与重做。

use std::collections::VecDeque;

use mw_world::{BlockId, BlockPos};

/// 默认最大撤销步数。
pub const DEFAULT_MAX_HISTORY: usize = 32;

/// 单格方块的变更记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Change {
    /// 世界方块坐标。
    pub pos: BlockPos,
    /// 修改前编号。
    pub old: BlockId,
    /// 修改后编号。
    pub new: BlockId,
}

/// 一次编辑操作产生的完整记录。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EditRecord {
    /// 操作标签，便于日志或界面展示。
    pub label: String,
    /// 实际发生变化的格子列表。
    pub changes: Vec<Change>,
}

/// 有界的撤销/重做栈。
#[derive(Clone, Debug)]
pub struct History {
    max_depth: usize,
    undo: VecDeque<EditRecord>,
    redo: Vec<EditRecord>,
}

impl Default for History {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_HISTORY)
    }
}

impl History {
    /// 创建指定最大深度的历史栈。
    pub fn new(max_depth: usize) -> Self {
        Self {
            max_depth,
            undo: VecDeque::new(),
            redo: Vec::new(),
        }
    }

    /// 最大撤销深度。
    pub fn max_depth(&self) -> usize {
        self.max_depth
    }

    /// 压入一条新编辑记录并清空重做栈；空变更或深度为 0 时忽略。
    pub fn push(&mut self, record: EditRecord) {
        if record.changes.is_empty() || self.max_depth == 0 {
            return;
        }
        self.redo.clear();
        self.push_undo_raw(record);
    }

    /// 直接压入撤销栈而不清空重做栈（供重做回写使用）。
    pub fn push_undo_raw(&mut self, record: EditRecord) {
        if record.changes.is_empty() || self.max_depth == 0 {
            return;
        }
        while self.undo.len() >= self.max_depth {
            self.undo.pop_front();
        }
        self.undo.push_back(record);
    }

    /// 直接压入重做栈而不改动撤销栈（供撤销回写使用）。
    pub fn push_redo_raw(&mut self, record: EditRecord) {
        if record.changes.is_empty() || self.max_depth == 0 {
            return;
        }
        if self.redo.len() >= self.max_depth {
            self.redo.remove(0);
        }
        self.redo.push(record);
    }

    /// 弹出最近一条可撤销记录。
    pub fn pop_undo(&mut self) -> Option<EditRecord> {
        self.undo.pop_back()
    }

    /// 弹出最近一条可重做记录。
    pub fn pop_redo(&mut self) -> Option<EditRecord> {
        self.redo.pop()
    }

    /// 当前可撤销步数。
    pub fn undo_len(&self) -> usize {
        self.undo.len()
    }

    /// 当前可重做步数。
    pub fn redo_len(&self) -> usize {
        self.redo.len()
    }

    /// 清空全部撤销与重做记录。
    pub fn clear(&mut self) {
        self.undo.clear();
        self.redo.clear();
    }
}
