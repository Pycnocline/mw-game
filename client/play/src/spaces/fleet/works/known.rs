//! 工厂已经知道载具和大环上的哪些方块，以及每种方块离开地面后归谁管。
use super::super::cargo::Cargo;
use mw_factory_host::FactoryState;
use mw_fleet::{pocket, Mouth};
use mw_items::ItemStack;
use mw_space_store::SpaceKey;
use mw_world::{BlockId, BlockPos, BlockRegistry};
use std::collections::{BTreeMap, BTreeSet};

pub(super) type Cells = BTreeMap<BlockPos, BlockId>;

/// 哪些格子可能变过。
pub(super) enum Stale {
    All,
    Cells(BTreeSet<BlockPos>),
}

/// 一种方块离开地面以后怎么办。
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Kind {
    /// 工厂用不着知道。
    Other,
    /// 机器和电力设备，载具和大环上都能运转。
    Runs,
    /// 管线：要看邻格，只在载具上运转。
    Line,
    /// 箱子、漏斗和熔炉：内容归底座，只让载具上的管线看见。
    Holds,
}

/// 工厂已经知道的载具和大环方块。
#[derive(Default)]
pub(in crate::spaces) struct Works {
    /// 每种方块离开地面后归谁管，第一次用到时算。
    pub(super) kinds: Vec<Kind>,
    pub(super) known: BTreeMap<SpaceKey, Cells>,
    /// 方块可能变过、还没报给工厂的空间。读档后全部要报一遍。
    pub(super) dirty: BTreeMap<SpaceKey, Stale>,
    /// 载具上的对接口。
    pub(in crate::spaces) docks: BTreeMap<(SpaceKey, BlockPos), Mouth>,
    /// 拆掉的机器里掉出来、还没处放的东西，按口袋坐标记。
    pub(super) spilled: BTreeMap<BlockPos, Vec<ItemStack>>,
}

impl Works {
    /// 读档后的载具和大环，工厂还不知道它们。
    pub fn restored(keys: impl Iterator<Item = SpaceKey>) -> Self {
        Self {
            dirty: keys.map(|key| (key, Stale::All)).collect(),
            ..Self::default()
        }
    }

    /// 这个空间的方块可能变了，要整个比对。
    pub fn touch(&mut self, key: SpaceKey) {
        self.dirty.insert(key, Stale::All);
    }

    /// 只有这一格变了。大环有几万格，挖放一次不必整座比对。`cell` 要先归到一圈以内。
    pub fn touch_cell(&mut self, key: SpaceKey, cell: BlockPos) {
        let stale = self.dirty.entry(key);
        if let Stale::Cells(cells) = stale.or_insert_with(|| Stale::Cells(BTreeSet::new())) {
            cells.insert(cell);
        }
    }

    /// 有机器或电力设备的口袋。
    pub fn pockets(&self) -> impl Iterator<Item = BlockPos> + '_ {
        let cells = |(key, cells): (&SpaceKey, &'_ Cells)| {
            let mine = cells.iter().filter(|(_, b)| self.owns(**b));
            mine.map(|(c, _)| pocket(*key, *c)).collect::<Vec<_>>()
        };
        self.known.iter().flat_map(cells)
    }

    pub fn has(&self, key: SpaceKey, cell: BlockPos) -> bool {
        let block = self.known.get(&key).and_then(|c| c.get(&cell));
        block.is_some_and(|b| self.owns(*b))
    }

    /// 内容归工厂管。
    fn owns(&self, block: BlockId) -> bool {
        matches!(kind_of(&self.kinds, block), Kind::Runs | Kind::Line)
    }
}

/// 每种方块离开地面后归谁管，按编号。
pub(super) fn kinds(factory: Option<&FactoryState>, blocks: &dyn BlockRegistry) -> Vec<Kind> {
    let cargo = Cargo::read(blocks);
    let kind = |id| match factory {
        Some(f) if f.rides(blocks, id) && f.looks_around(id) => Kind::Line,
        Some(f) if f.rides(blocks, id) => Kind::Runs,
        _ if cargo.takes(id) => Kind::Holds,
        _ => Kind::Other,
    };
    (0..blocks.len() as u32).map(BlockId).map(kind).collect()
}

/// 编号 `block` 的方块归谁管。
pub(super) fn kind_of(kinds: &[Kind], block: BlockId) -> Kind {
    let kind = kinds.get(block.0 as usize);
    kind.copied().unwrap_or(Kind::Other)
}
