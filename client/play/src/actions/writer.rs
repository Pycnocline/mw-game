//! 地形域的写入口。

use mw_mod_terrain::TerrainWrite;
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
