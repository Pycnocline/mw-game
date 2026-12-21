//! 撤销记录：只留最近 5 次实际改动，逆序撤销，逐格复核格子版本，任何一格不符就整条保留。

/// 保留的撤销条数。
pub const UNDO_DEPTH: usize = 5;

/// 一格的改动。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// 格坐标。
    pub cell: super::Cell,
    /// 改动前的方块编号。
    pub before: u32,
    /// 改动后的方块编号。
    pub after: u32,
    /// 改动前的格子版本。
    pub version_before: u32,
    /// 改动后的格子版本。
    pub version_after: u32,
}

/// 撤销失败。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndoError {
    /// 没有可撤销的记录。
    Nothing,
    /// 某格当前版本与记录不符，整条记录保留，什么都不改。
    Conflict {
        /// 冲突的格。
        cell: super::Cell,
    },
}

/// 撤销记录栈。
#[derive(Debug, Clone, Default)]
pub struct UndoLog {
    records: Vec<Vec<Change>>,
}

impl UndoLog {
    /// 记一次操作；空改动（预览或全部跳过）不入账，超过 [`UNDO_DEPTH`] 丢弃最旧的。
    pub fn push(&mut self, changes: Vec<Change>) {
        if changes.is_empty() {
            return;
        }
        self.records.push(changes);
        if self.records.len() > UNDO_DEPTH {
            self.records.remove(0);
        }
    }

    /// 全部记录，最旧的在前（存档用）。
    pub fn records(&self) -> &[Vec<Change>] {
        &self.records
    }

    /// 由存档里的记录恢复，只保留最近 [`UNDO_DEPTH`] 条。
    pub fn from_records(mut records: Vec<Vec<Change>>) -> Self {
        records.retain(|r| !r.is_empty());
        let extra = records.len().saturating_sub(UNDO_DEPTH);
        records.drain(..extra);
        Self { records }
    }

    /// 现存记录条数。
    pub fn len(&self) -> usize {
        self.records.len()
    }

    /// 是否没有记录。
    pub fn is_empty(&self) -> bool {
        self.records.is_empty()
    }

    /// 撤销最近一条。`version_of` 给出各格当前版本，须等于记录里的 `version_after`；
    /// 成功时返回按逆序排列的改动，调用方把每格还原为 `before` 与 `version_before`。
    pub fn undo(
        &mut self,
        version_of: impl Fn(super::Cell) -> u32,
    ) -> Result<Vec<Change>, UndoError> {
        let rec = self.records.last().ok_or(UndoError::Nothing)?;
        if let Some(c) = rec.iter().find(|c| version_of(c.cell) != c.version_after) {
            return Err(UndoError::Conflict { cell: c.cell });
        }
        let mut done = self.records.pop().unwrap_or_default();
        done.reverse();
        Ok(done)
    }
}
