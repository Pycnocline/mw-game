//! 开厂时从哪里读档。

use mw_save::{DirStore, StateStore};

/// 开厂时读档的来源。
pub(crate) enum Source<'a> {
    Empty,
    Dir(&'a mut DirStore),
    Plain(&'a mut dyn StateStore),
}

impl Source<'_> {
    pub(crate) fn state(&mut self) -> Option<&mut dyn StateStore> {
        match self {
            Self::Empty => None,
            Self::Dir(dir) => Some(&mut **dir),
            Self::Plain(store) => Some(&mut **store),
        }
    }
}
