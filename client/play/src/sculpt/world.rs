//! 将 `VoxelGame` 适配为 `mw_sculpt::SculptWorld`：按区块批写并维护交互标记与容器锁。

use crate::game::VoxelGame;
use mw_sculpt::SculptWorld;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, ChunkPos, LocalPos};
use std::collections::BTreeMap;

pub(crate) struct GameSculptWorld<'a> {
    game: &'a mut VoxelGame,
}

impl<'a> GameSculptWorld<'a> {
    pub(crate) fn new(game: &'a mut VoxelGame) -> Self {
        Self { game }
    }
}

impl SculptWorld for GameSculptWorld<'_> {
    fn block(&self, pos: BlockPos) -> Option<BlockId> {
        self.game.dim.streamer.world().block(pos)
    }

    fn is_stateful(&self, id: BlockId) -> bool {
        let reg = &*self.game.registry;
        reg.is_usable(id)
            || self.game.is_fill(id)
            || reg.body(id).is_some()
            || reg
                .def(id)
                .and_then(|d| mw_mod_containers::lock_slots(&d.name))
                .is_some()
    }

    fn is_solid(&self, id: BlockId) -> bool {
        self.game.registry.is_solid(id)
    }

    fn is_liquid(&self, id: BlockId) -> bool {
        self.game.registry.is_liquid(id)
    }

    fn may_edit(&self, pos: BlockPos) -> bool {
        self.game.dim.streamer.world().may_edit(pos)
    }

    fn apply_batch(&mut self, edits: &[(BlockPos, BlockId)]) -> usize {
        if edits.is_empty() {
            return 0;
        }
        let mut by_chunk: BTreeMap<ChunkPos, Vec<(LocalPos, BlockId)>> = BTreeMap::new();
        let mut changed_positions = Vec::new();
        {
            let world = self.game.dim.streamer.world();
            for &(pos, id) in edits {
                if let Some(old) = world.block(pos) {
                    if old != id && world.may_edit(pos) {
                        changed_positions.push(pos);
                    }
                }
                by_chunk
                    .entry(pos.chunk())
                    .or_default()
                    .push((pos.local(), id));
            }
        }
        let reg = self.game.registry.clone();
        let mut changed = 0;
        {
            let world = self.game.dim.streamer.world_mut();
            for (chunk, list) in by_chunk {
                changed += world.edit_chunk(chunk, &list, &*reg);
            }
        }
        if changed > 0 {
            for pos in changed_positions {
                self.game.drop_lock(pos);
                self.game.dim.streamer.mark_interactive(pos);
            }
        }
        changed
    }
}
