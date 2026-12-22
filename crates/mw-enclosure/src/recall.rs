//! 没载入的格按空间上次成形时的样子答：内部是空的，门是门，其余边界是墙。

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};

use mw_world::{BlockAccess, BlockId, BlockPos, ChunkPos};

use crate::gaps::touches;
use crate::scan::Formed;
use crate::shell::Shell;

/// 上次成形时的样子，加上那之后改过的格。
#[derive(Clone, Copy)]
pub(crate) struct Last<'a> {
    pub formed: &'a Formed,
    pub edits: &'a BTreeMap<BlockPos, Shell>,
}

impl Last<'_> {
    fn shell(&self, pos: BlockPos) -> Option<Shell> {
        if let Some(&shell) = self.edits.get(&pos) {
            return Some(shell);
        }
        if self.formed.interior.contains(pos) {
            Some(Shell::Open)
        } else if self.formed.doors.binary_search(&pos).is_ok() {
            Some(Shell::Door)
        } else {
            touches(&self.formed.interior, pos).then_some(Shell::Wall)
        }
    }
}

/// 检测看到的世界。只给检测用：`block` 返回的是边界分类的代号，用 [`decode`] 还原。
pub(crate) struct Recalled<'a, W: ?Sized, F> {
    pub world: &'a W,
    pub classify: F,
    pub last: Option<Last<'a>>,
    /// 问到过却不在场的区块。
    pub absent: RefCell<&'a mut BTreeSet<ChunkPos>>,
}

pub(crate) fn decode(code: BlockId) -> Shell {
    match code.0 {
        0 => Shell::Open,
        1 => Shell::Wall,
        _ => Shell::Door,
    }
}

impl<W: BlockAccess + ?Sized, F: Fn(BlockId) -> Shell> BlockAccess for Recalled<'_, W, F> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        let shell = match self.world.block(pos) {
            Some(b) => (self.classify)(b),
            None => {
                self.absent.borrow_mut().insert(pos.chunk());
                self.last?.shell(pos)?
            }
        };
        Some(BlockId(match shell {
            Shell::Open => 0,
            Shell::Wall => 1,
            Shell::Door => 2,
        }))
    }
}
