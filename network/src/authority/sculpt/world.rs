//! 将服务端地形快照与方块规则表适配为 `mw_sculpt::SculptWorld` 与 `BlockRegistry`。

use crate::authority::block_table::BlockTable;
use crate::authority::state::AuthorityState;
use crate::authority::terrain::TerrainSnapshot;
use mw_mod_containers::Containers;
use mw_sculpt::SculptWorld;
use mw_world::{BlockDef, BlockId, BlockPos, BlockRegistry, Registry};
use std::collections::BTreeMap;

/// 基于服务端存档名称表与参考定义的最小 `BlockRegistry` 适配器。
pub(super) struct ServerBlockReg<'a> {
    table: &'a BlockTable,
    names: &'a [String],
    reference: &'static Registry,
}

impl<'a> ServerBlockReg<'a> {
    pub(super) fn new(
        table: &'a BlockTable,
        names: &'a [String],
        reference: &'static Registry,
    ) -> Self {
        Self {
            table,
            names,
            reference,
        }
    }
}

impl BlockRegistry for ServerBlockReg<'_> {
    fn def(&self, id: BlockId) -> Option<&BlockDef> {
        let name = self.names.get(id.0 as usize)?;
        self.reference
            .lookup(name)
            .and_then(|r| self.reference.def(r))
    }

    fn lookup(&self, name: &str) -> Option<BlockId> {
        self.table
            .id(name)
            .or_else(|| self.table.id(&name.to_ascii_lowercase()))
    }

    fn len(&self) -> usize {
        self.names.len()
    }
}

/// 在服务端权威地形快照上执行 `mw_sculpt` 规则的世界适配器。
///
/// 写入仅累积在 `writes` 中，待整条命令通过权限与状态校验后由宿主打入 `terrain::bulk` 事务。
pub(super) struct ServerSculptWorld<'a> {
    terrain: &'a TerrainSnapshot,
    table: &'a BlockTable,
    names: &'a [String],
    reference: &'static Registry,
    containers: &'a Containers,
    grants: &'a crate::authority::grants::AuthorityGrants,
    ticket: [u8; 32],
    pub(super) writes: BTreeMap<BlockPos, BlockId>,
}

impl<'a> ServerSculptWorld<'a> {
    pub(super) fn new(
        st: &'a AuthorityState,
        terrain: &'a TerrainSnapshot,
        reference: &'static Registry,
        ticket: [u8; 32],
    ) -> Self {
        Self {
            terrain,
            table: &st.block_table,
            names: &st.block_names,
            reference,
            containers: &st.chests.containers,
            grants: &st.grants,
            ticket,
            writes: BTreeMap::new(),
        }
    }
}

impl SculptWorld for ServerSculptWorld<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        if let Some(&id) = self.writes.get(&pos) {
            return Some(id);
        }
        let chunk = self.terrain.chunks.get(&pos.chunk())?;
        Some(chunk.get(pos.local()))
    }

    fn is_stateful(&self, id: BlockId) -> bool {
        let Some(name) = self.names.get(id.0 as usize) else {
            return false;
        };
        if self.table.body(id).is_some() || mw_mod_containers::lock_slots(name).is_some() {
            return true;
        }
        self.reference
            .lookup(name)
            .is_some_and(|r| self.reference.is_usable(r) || self.reference.body(r).is_some())
    }

    fn is_solid(&self, id: BlockId) -> bool {
        self.table.is_solid(id)
    }

    fn is_liquid(&self, id: BlockId) -> bool {
        self.names
            .get(id.0 as usize)
            .and_then(|name| self.reference.lookup(name))
            .is_some_and(|r| self.reference.is_liquid(r))
    }

    fn may_edit(&self, pos: BlockPos) -> bool {
        let p = [pos.x, pos.y, pos.z];
        self.containers.locks.get(p).is_none()
            && self.containers.disposals.get(p).is_none()
            && self.grants.can_edit(&self.ticket, pos.chunk()).is_some()
    }

    fn apply_batch(&mut self, edits: &[(BlockPos, BlockId)]) -> usize {
        let mut changed = 0;
        for &(pos, id) in edits {
            let Some(old) = self.block(pos) else {
                continue;
            };
            if old != id {
                self.writes.insert(pos, id);
                changed += 1;
            }
        }
        changed
    }
}
