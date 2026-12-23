//! 用另一份方块表补上本表不认识的方块。
use super::Catalog;
use mw_world::BlockId;

impl Catalog {
    /// 两份表的编号须已对齐（见 [`Catalog::renumbered`]）。`missing` 说明哪些编号本表不认识，
    /// 只有它们改用 `other` 里的样子。底座方块和玩法包方块分开登记时用。
    #[must_use]
    pub fn patched(mut self, other: &Self, missing: impl Fn(BlockId) -> bool) -> Self {
        let ids = (0..self.cells.len().min(other.cells.len()) as u32).map(BlockId);
        for id in ids.filter(|id| missing(*id)) {
            let i = id.0 as usize;
            self.cells[i] = other.cells[i];
            self.solid[i] = other.solid[i];
            self.liquid[i] = other.liquid[i];
            self.tough[i] = other.tough[i];
            self.wild[i] = other.wild[i];
            self.leans[i] = other.leans[i];
            self.core[i] = other.core[i];
            if let Some(name) = other.parts.get(&id) {
                self.parts.insert(id, name);
            }
            if let Some(all) = other.turned.get(&id) {
                self.turned.insert(id, *all);
            }
            if let Some(way) = other.ahead.get(&id) {
                self.ahead.insert(id, *way);
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{BlockDef, Registry};

    #[test]
    fn only_blocks_the_first_table_lacks_come_from_the_second() {
        let table = |names: &[&str]| {
            let mut r = Registry::new();
            for name in names {
                r.register(BlockDef::solid(name, 1)).unwrap();
            }
            let ids: Vec<_> = ["base:air", "a", "b", "c"].map(|n| r.lookup(n)).into();
            let read = Catalog::read(&r, r.len(), |_| false).renumbered(&ids);
            (read, ids)
        };
        use mw_world::BlockRegistry;
        let (base, known) = table(&["a"]);
        let (packs, _) = table(&["b"]);
        assert!(base.cell(BlockId(2)).is_none());
        let all = base.patched(&packs, |id| known[id.0 as usize].is_none());
        let there = [1, 2, 3].map(|i| all.cell(BlockId(i)).is_some());
        assert_eq!(there, [true, true, false]);
        assert!(!all.wild(BlockId(2)) && all.wild(BlockId(3)));
    }
}
