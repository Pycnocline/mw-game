//! 雕刻会话扩展方法：撤销与重做执行。

use crate::history::EditRecord;
use crate::session::SculptSession;
use crate::world_ops::{EditSummary, SculptError, SculptWorld};

impl SculptSession {
    /// 撤销最近 `steps` 步编辑。
    pub fn exec_undo<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        steps: usize,
    ) -> Result<EditSummary, SculptError> {
        self.exec_history(world, steps, true)
    }

    /// 重做最近 `steps` 步撤销。
    pub fn exec_redo<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        steps: usize,
    ) -> Result<EditSummary, SculptError> {
        self.exec_history(world, steps, false)
    }

    fn exec_history<W: SculptWorld + ?Sized>(
        &mut self,
        world: &mut W,
        steps: usize,
        undo: bool,
    ) -> Result<EditSummary, SculptError> {
        if steps == 0 {
            return Err(SculptError::InvalidParam("steps must be at least 1".into()));
        }
        let avail = if undo {
            self.history.undo_len()
        } else {
            self.history.redo_len()
        };
        if avail == 0 {
            return Err(SculptError::EmptyHistory);
        }
        let mut total_summary = EditSummary::default();
        for _ in 0..steps {
            let record = if undo {
                self.history.pop_undo()
            } else {
                self.history.pop_redo()
            };
            let Some(record) = record else { break };
            match apply_record(world, &record, undo) {
                Ok(s) => {
                    total_summary.changed += s.changed;
                    total_summary.skipped_stateful += s.skipped_stateful;
                    total_summary.total += s.total;
                    if undo {
                        self.history.push_redo_raw(record);
                    } else {
                        self.history.push_undo_raw(record);
                    }
                }
                Err(e) => {
                    if undo {
                        self.history.push_undo_raw(record);
                    } else {
                        self.history.push_redo_raw(record);
                    }
                    return Err(e);
                }
            }
        }
        Ok(total_summary)
    }
}

fn apply_record<W: SculptWorld + ?Sized>(
    world: &mut W,
    record: &EditRecord,
    undo: bool,
) -> Result<EditSummary, SculptError> {
    let mut batch = Vec::with_capacity(record.changes.len());
    let mut skipped_stateful = 0;
    let iter: Box<dyn Iterator<Item = _>> = if undo {
        Box::new(record.changes.iter().rev())
    } else {
        Box::new(record.changes.iter())
    };
    for c in iter {
        let Some(cur) = world.block(c.pos) else {
            return Err(SculptError::UnloadedChunk(c.pos.chunk()));
        };
        let target = if undo { c.old } else { c.new };
        if cur == target {
            continue;
        }
        if world.is_stateful(cur) || world.is_stateful(target) || !world.may_edit(c.pos) {
            skipped_stateful += 1;
            continue;
        }
        batch.push((c.pos, target));
    }
    let changed = if batch.is_empty() {
        0
    } else {
        world.apply_batch(&batch)
    };
    Ok(EditSummary {
        changed,
        skipped_stateful,
        total: record.changes.len(),
    })
}
