//! F3 调试面板要显示的世界信息：准星方块的名称，以及某格的天光和方块光。只读。

use crate::game::VoxelGame;
use glam::IVec3;
use mw_world::{BlockPos, BlockRegistry};

/// 一格的光照，各 0 到 15。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LightLevels {
    pub sky: u8,
    pub block: u8,
}

/// 把一格的光照字节拆成天光（高四位）和方块光（低四位）。
pub fn unpack_light(byte: u8) -> LightLevels {
    LightLevels {
        sky: byte >> 4,
        block: byte & 0x0f,
    }
}

impl VoxelGame {
    /// 准星方块的注册名（如 `base:stone`）；区块没加载返回 `None`。
    pub fn block_name_at(&self, cell: IVec3) -> Option<String> {
        let id = self.block(BlockPos::new(cell.x, cell.y, cell.z))?;
        Some(self.registry().def(id)?.name.clone())
    }

    /// 某格的光照；区块或光照数据没加载返回 `None`。
    pub fn light_at(&self, cell: IVec3) -> Option<LightLevels> {
        let pos = BlockPos::new(cell.x, cell.y, cell.z);
        let data = self.streamer.world().light_chunk(pos.chunk())?;
        Some(unpack_light(data[pos.local().index()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_byte_splits_into_sky_and_block() {
        assert_eq!(unpack_light(0xf3), LightLevels { sky: 15, block: 3 });
        assert_eq!(unpack_light(0x00), LightLevels { sky: 0, block: 0 });
    }
}
