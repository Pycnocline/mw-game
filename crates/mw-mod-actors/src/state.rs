//! 域状态：台账、时钟、名称表、规格与修订。

use crate::ActorEvent;
use mw_runtime::{ActorBook, ActorSpec, Handle, NameTable};
use std::collections::BTreeMap;

/// 生物域状态。只经 [`crate::commit`] 与读档改变。
#[derive(Clone, Debug)]
pub struct ActorsState {
    pub(crate) book: ActorBook,
    pub(crate) clock_ms: u64,
    pub(crate) names: NameTable,
    pub(crate) config: BTreeMap<String, ActorSpec>,
    pub(crate) specs: BTreeMap<Handle, ActorSpec>,
    pub(crate) seed: u64,
    pub(crate) rev: u64,
    pub(crate) entity_revs: BTreeMap<u64, u64>,
    pub(crate) pending: Vec<ActorEvent>,
}

impl ActorsState {
    /// 空状态。`kinds` 是本世界登记的种类名称（`base:` 命名空间）与规格，名称表按给定顺序编号。
    pub fn new(seed: u64, kinds: &[(&str, ActorSpec)]) -> Result<Self, String> {
        let config: BTreeMap<String, ActorSpec> =
            kinds.iter().map(|(n, s)| ((*n).to_owned(), *s)).collect();
        let names = NameTable::from_names(kinds.iter().map(|(n, _)| (*n).to_owned()).collect())
            .map_err(|e| format!("生物种类名称无效：{e:?}"))?;
        Ok(Self::assemble(seed, config, names, ActorBook::new(), 0))
    }

    pub(crate) fn assemble(
        seed: u64,
        config: BTreeMap<String, ActorSpec>,
        names: NameTable,
        book: ActorBook,
        clock_ms: u64,
    ) -> Self {
        let specs = names
            .names()
            .iter()
            .filter_map(|n| Some((names.handle(n)?, *config.get(n)?)))
            .collect();
        Self {
            book,
            clock_ms,
            names,
            config,
            specs,
            seed,
            rev: 0,
            entity_revs: BTreeMap::new(),
            pending: Vec::new(),
        }
    }

    /// 取走已入队、等待下一刻发出的生命周期事件。
    pub fn take_events(&mut self) -> Vec<ActorEvent> {
        std::mem::take(&mut self.pending)
    }

    /// 已入队事件数。
    pub fn pending_events(&self) -> usize {
        self.pending.len()
    }
}
