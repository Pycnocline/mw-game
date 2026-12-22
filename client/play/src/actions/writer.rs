//! 地形域的写入口。

use mw_mod_terrain::{TerrainStage, TerrainState, TerrainWrite};
use mw_world::{BlockAccess, BlockId, BlockPos, Registry, World};

/// 把地形域的差量写进世界，区块修改记录与事件同玩家编辑一样。
pub(crate) struct WorldWriter<'a> {
    pub world: &'a mut World,
    pub reg: &'a Registry,
    /// 世界拒绝写入的格数。核对阶段已排除，出现即是程序错误。
    pub refused: u32,
}

impl TerrainWrite for WorldWriter<'_> {
    fn set(&mut self, pos: [i32; 3], block: BlockId) {
        let at = BlockPos::new(pos[0], pos[1], pos[2]);
        self.world.set_block_with(at, block, self.reg);
        if self.world.block(at) != Some(block) {
            self.refused += 1;
        }
    }

    fn set_many(&mut self, chunk: [i32; 3], sets: &[([i32; 3], BlockId)]) {
        let at = |p: [i32; 3]| BlockPos::new(p[0], p[1], p[2]);
        let edits: Vec<_> = sets.iter().map(|&(p, b)| (at(p).local(), b)).collect();
        let chunk = mw_world::ChunkPos::new(chunk[0], chunk[1], chunk[2]);
        self.world.edit_chunk(chunk, &edits, self.reg);
        let missed = sets
            .iter()
            .filter(|&&(p, b)| self.world.block(at(p)) != Some(b));
        self.refused += missed.count() as u32;
    }
}

/// 经地形域提交绝对写入差量，推进涉及区块的修订并丢弃动作侧待发清单。
///
/// 任一目标格未加载或被宿主编辑检查拒绝时整批拒绝，不改世界也不推进修订。
/// 返回 `(被触及区块升序去重, 实际发生变化的坐标)`。
pub(crate) fn commit_terrain_checked(
    world: &mut World,
    reg: &Registry,
    terrain: &mut TerrainState,
    sets: &[(BlockPos, BlockId)],
    now_ms: u64,
) -> (Vec<[i32; 3]>, Vec<BlockPos>) {
    if sets.is_empty() {
        return (Vec::new(), Vec::new());
    }
    let mut stage = TerrainStage::default();
    let mut changed = Vec::new();
    for &(pos, block) in sets {
        let Some(old) = world.block(pos) else {
            return (Vec::new(), Vec::new());
        };
        if !world.may_edit(pos) {
            return (Vec::new(), Vec::new());
        }
        stage.set([pos.x, pos.y, pos.z], block);
        if old != block {
            changed.push(pos);
        }
    }
    let mut writer = WorldWriter {
        world,
        reg,
        refused: 0,
    };
    let touched = mw_mod_terrain::commit(&mut writer, terrain, &stage, now_ms);
    // 非动作路径不进入 `base:actions` 的“本条请求改写”清单。
    terrain.take_changes();
    debug_assert_eq!(writer.refused, 0);
    (touched, changed)
}
