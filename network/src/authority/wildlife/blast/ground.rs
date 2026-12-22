//! 冲击波读到的世界：地形快照、规则和点火人的编辑权。

use super::Owner;
use crate::authority::death_scatter::table_index;
use crate::authority::state::AuthorityState;
use crate::authority::wildlife::physics_view::Cells;
use crate::authority::AuthorityGrants;
use anyhow::{anyhow, Result};
use mw_mod_blast::{BlastRead, Cell, ChunkCells, Pos, Rules};
use mw_mod_physics::PhysicsRead;
use mw_runtime::action::ResKey;
use mw_world::{BlockId, BlockRegistry, ChunkPos, Registry, CHUNK_SIZE};
use std::cell::RefCell;
use std::collections::BTreeMap;

/// 按方块编号查的规则与掉落。
pub(in crate::authority::wildlife) struct Known {
    pub(in crate::authority::wildlife) rules: Rules,
    /// 掉落物在世界物品表里的编号。
    pub(super) loot: Vec<Option<u32>>,
}

/// 查过的区块能不能炸。
pub(super) type Permits = RefCell<BTreeMap<ChunkPos, bool>>;

pub(super) struct Ground<'a> {
    pub(super) cells: Cells<'a>,
    pub(super) rules: &'a Rules,
    pub(super) grants: &'a AuthorityGrants,
    pub(super) owner: Owner,
    pub(super) permits: &'a Permits,
}

impl Ground<'_> {
    fn permitted(&self, chunk: ChunkPos) -> bool {
        let look = || match self.owner {
            Owner::Player(player) => self.grants.owns(player, chunk),
            Owner::Signal => self.grants.everyone_owns(chunk),
        };
        *self.permits.borrow_mut().entry(chunk).or_insert_with(look)
    }

    fn may_edit(&self, p: Pos) -> bool {
        let [x, y, z] = p.map(|v| v.div_euclid(CHUNK_SIZE));
        self.permitted(ChunkPos::new(x, y, z))
    }

    /// 此刻可以改动的方块；没有编辑权的区块当作读不到。
    pub(super) fn block(&self, p: Pos) -> Option<BlockId> {
        self.cells.block(p).filter(|_| self.may_edit(p))
    }
}

impl BlastRead for Ground<'_> {
    fn cell(&self, p: Pos) -> Option<Cell> {
        // 没加载的答不出，引信和波会等它；别人的地界照实答“炸不坏”，不必等。
        let block = self.cells.block(p)?;
        Some(if self.may_edit(p) {
            self.rules.cell(block)
        } else {
            Cell::HARD
        })
    }

    fn chunk(&self, [x, y, z]: Pos, out: &mut ChunkCells) -> bool {
        let pos = ChunkPos::new(x, y, z);
        let Some(chunk) = self.cells.terrain.chunks.get(&pos) else {
            return false;
        };
        if !self.permitted(pos) {
            out.fill(Cell::HARD);
            return true;
        }
        for ((_, block), cell) in chunk.iter().zip(out.iter_mut()) {
            *cell = self.rules.cell(block);
        }
        true
    }
}

/// 掉落在方块表上的换算：没有显式物品表的世界一律不掉。
pub(super) fn known(st: &AuthorityState, blocks: &dyn BlockRegistry) -> Result<Known> {
    let mut plain = Registry::new();
    mw_worldgen::Palette::register(&mut plain)
        .and_then(|_| mw_sandbox::blocks::register_basic_blocks(&mut plain))
        .and_then(|_| mw_sandbox::doors::register_door_blocks(&mut plain))
        .and_then(|_| mw_sandbox::construction::register_construction_blocks(&mut plain))
        .map_err(|e| anyhow!("blast rules: {e}"))?;
    let loot = |name: &String| {
        let item = mw_sandbox::mapping::drop_for_block(st.players.registry(), name)?;
        table_index(st, &ResKey::plain(item))
    };
    Ok(Known {
        rules: Rules::new(blocks, |name| plain.lookup(name).is_some()),
        loot: st.block_names.iter().map(loot).collect(),
    })
}
