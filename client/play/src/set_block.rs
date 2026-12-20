//! `/setblock`：在指定格放一个方块。只做校验和写入，不碰玩家背包。

use crate::game::VoxelGame;
use glam::IVec3;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 高度范围之外的格不接受，避免命令把方块写到永远不会加载的地方。
const MAX_ABS_Y: i32 = 4096;
const MAX_ABS_XZ: i32 = 30_000_000;

impl VoxelGame {
    /// 把 `at` 格换成 `name`（`air` 即清除；不带命名空间时先试 `base:` 前缀）。
    /// 区块没加载、坐标越界、方块没注册，或新旧方块任一带有玩家可操作的状态（箱子、机器等），都返回错误文字。
    /// 成功时返回方块的注册名。写入会计入该区块的修改记录，随存档保存。
    pub fn set_block_checked(&mut self, at: IVec3, name: &str) -> Result<String, String> {
        if at.y.abs() > MAX_ABS_Y || at.x.abs() > MAX_ABS_XZ || at.z.abs() > MAX_ABS_XZ {
            return Err(crate::i18n::tr("play.setblock.out_of_range"));
        }
        let pos = BlockPos::new(at.x, at.y, at.z);
        let id = if name == "air" {
            Some(AIR)
        } else {
            self.registry
                .lookup(name)
                .or_else(|| self.registry.lookup(&format!("base:{name}")))
        }
        .ok_or_else(|| crate::i18n::tr_args("play.setblock.unknown", &[("name", name)]))?;
        let old = self
            .block(pos)
            .ok_or_else(|| crate::i18n::tr("play.setblock.unloaded"))?;
        let usable = |b| self.registry.is_usable(b);
        if usable(id) || usable(old) {
            return Err(crate::i18n::tr("play.setblock.stateful"));
        }
        let shown = self
            .registry
            .def(id)
            .map_or_else(|| name.to_string(), |d| d.name.clone());
        self.set_block(pos, id)
            .ok_or_else(|| crate::i18n::tr("play.container.take_first"))?;
        Ok(shown)
    }
}
