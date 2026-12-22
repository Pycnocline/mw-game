//! 占好几格的机器：哪些格子属于它，从任意一格都能找到它。
//!
//! 格子由主格方块推出来，不看世界里的占位方块，所以占位格所在的区块没载入也不影响接线。

use crate::entities::BlockEntities;
use crate::factory::Factory;
use mw_world::{body::Cell, BlockId, BlockPos, BlockRegistry, Body, AIR};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 主格以外的各格。
type Cells = Arc<[Cell]>;

#[derive(Default)]
pub(crate) struct Bodies {
    kinds: BTreeMap<BlockId, Cells>,
    /// 已放下的多格机器：主格到各格偏移。
    placed: BTreeMap<BlockPos, Cells>,
    /// 其余各格到主格。
    home: BTreeMap<BlockPos, BlockPos>,
    /// 几台连成一台用：其余各台的主格到领头那台的主格。
    lead: BTreeMap<BlockPos, BlockPos>,
    /// 领头那台带着哪几台。
    led: BTreeMap<BlockPos, Vec<BlockPos>>,
}

impl Bodies {
    /// 主格 `pos` 换成了 `block`；不是多格机器就只清掉旧的。
    pub(crate) fn set(&mut self, pos: BlockPos, block: BlockId) {
        for cell in self.placed.remove(&pos).iter().flat_map(|c| c.iter()) {
            let at = pos.offset(cell.at);
            if self.home.get(&at) == Some(&pos) {
                self.home.remove(&at);
            }
        }
        if let Some(cells) = self.kinds.get(&block) {
            self.home
                .extend(cells.iter().map(|c| (pos.offset(c.at), pos)));
            self.placed.insert(pos, cells.clone());
        }
    }

    /// `pos` 这一格所属机器的主格，连成一台的给领头那台；自己就是那个主格时为空。
    pub(crate) fn home(&self, pos: BlockPos) -> Option<BlockPos> {
        let own = self.home.get(&pos).copied();
        self.lead.get(&own.unwrap_or(pos)).copied().or(own)
    }

    /// 主格 `home` 的机器的其余各格，按偏移升序；它带着别的机器时，那些机器的各格接在后面。
    pub(crate) fn cells(&self, home: BlockPos) -> impl Iterator<Item = BlockPos> + '_ {
        let led = self.led.get(&home).into_iter().flatten().copied();
        let fills = |home: BlockPos| {
            let cells = self.placed.get(&home).into_iter().flat_map(|c| c.iter());
            cells.map(move |c| home.offset(c.at))
        };
        fills(home).chain(led.flat_map(move |h| std::iter::once(h).chain(fills(h))))
    }

    /// 让 `lead` 带着 `others`，空的就是各归各。返回有没有变。
    /// 带着的不必是机器，占的格子在这里登记，散开时一并去掉。
    fn join(&mut self, lead: BlockPos, others: &[(BlockPos, BlockId)]) -> bool {
        let homes: Vec<_> = others.iter().map(|o| o.0).collect();
        if self.led.get(&lead).map_or(&[][..], |o| o) == homes {
            return false;
        }
        for old in self.led.remove(&lead).into_iter().flatten() {
            if self.lead.get(&old) == Some(&lead) {
                self.lead.remove(&old);
                self.set(old, AIR);
            }
        }
        for &(home, block) in others {
            self.lead.insert(home, lead);
            self.set(home, block);
        }
        if !homes.is_empty() {
            self.led.insert(lead, homes);
        }
        true
    }

    /// 是不是占好几格的机器。
    pub(crate) fn is_wide(&self, block: BlockId) -> bool {
        self.kinds.get(&block).is_some_and(|c| !c.is_empty())
    }

    /// 两种方块占的格子是否一样。
    pub(crate) fn same(&self, a: BlockId, b: BlockId) -> bool {
        self.kinds.get(&a) == self.kinds.get(&b)
    }
}

impl BlockEntities {
    /// `pos` 所属机器的主格：占位格给出主格，其余位置原样返回。
    pub fn home(&self, pos: BlockPos) -> BlockPos {
        self.bodies.home(pos).unwrap_or(pos)
    }
}

impl Factory {
    /// 几件连成一台用：`others`（主格和方块）的每一格都通到 `lead`，电缆、管道和窗口都认它；
    /// 传空的就各归各。有变化时重新接线。
    pub fn join_bodies(&mut self, lead: BlockPos, others: &[(BlockPos, BlockId)]) {
        if self.machines.bodies.join(lead, others) {
            self.rewire_all();
        }
    }

    /// 照方块表登记多格机器：各朝向算同一台机器，任意一格都通到主格。
    /// 在各内容装好机器种类之后调用。
    pub fn register_bodies(&mut self, blocks: &dyn BlockRegistry) {
        for i in 0..blocks.len() as u32 {
            let id = BlockId(i);
            let Some(Body::Home(cells)) = blocks.body(id) else {
                continue;
            };
            let first = blocks.state(id).map_or(id, |s| s.first);
            if first != id {
                self.alias_block(first, id);
            }
            self.cables.note_body(first, id, cells);
            self.power.sky.note_body(id, cells);
            self.machines.bodies.kinds.insert(id, cells.clone());
        }
    }
}
