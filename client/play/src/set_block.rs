//! `/setblock`：在指定格放一个方块。只做校验和写入，不碰玩家背包。

use crate::game::VoxelGame;
use glam::IVec3;
use mw_core::names::{bare_name, closest, find, standard_name, Named};
use mw_world::{BlockId, BlockPos, BlockRegistry, AIR};

/// 高度范围之外的格不接受，避免命令把方块写到永远不会加载的地方。
const MAX_ABS_Y: i32 = 4096;

impl VoxelGame {
    /// 把 `at` 格换成 `name`（`air` 即清除；不带命名空间时先试 `base:` 前缀）。
    /// 区块没加载、坐标越界、方块没注册，或新旧方块任一带有玩家可操作的状态（箱子、机器等），都返回错误文字。
    /// 成功时返回方块的注册名。写入会计入该区块的修改记录，随存档保存。
    pub fn set_block_checked(&mut self, at: IVec3, name: &str) -> Result<String, String> {
        if i64::from(at.y).abs() > i64::from(MAX_ABS_Y)
            || !mw_world::in_horizontal_bounds(i64::from(at.x), i64::from(at.z))
        {
            return Err(crate::i18n::tr("play.setblock.out_of_range"));
        }
        let pos = BlockPos::new(at.x, at.y, at.z);
        let id = self.find_block(name)?;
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

    /// 全部方块的标准名和当前语言显示名，给指令查找和补全用。
    pub fn block_names(&self) -> Vec<Named> {
        (0..self.registry.len())
            .filter_map(|i| {
                let def = self.registry.def(BlockId(u32::try_from(i).ok()?))?;
                let label = crate::i18n::item_name(&bare_name(&def.name), "");
                Some(Named::new(&def.name, label))
            })
            .collect()
    }

    /// 按标准名或显示名找方块，`base:` 可省、不分大小写；找不到时列出最接近的。
    pub fn find_block(&self, word: &str) -> Result<BlockId, String> {
        let bare = bare_name(word);
        if bare == "air" {
            return Ok(AIR);
        }
        let direct = self
            .registry
            .lookup(&standard_name(word))
            .or_else(|| self.registry.lookup(&bare));
        if let Some(id) = direct {
            return Ok(id);
        }
        let list = self.block_names();
        if let Some(n) = find(&list, word) {
            if let Some(id) = self.registry.lookup(&n.id) {
                return Ok(id);
            }
        }
        let near: Vec<String> = closest(&list, word, 5)
            .iter()
            .map(|n| format!("{} {}", n.id, n.label).trim_end().to_owned())
            .collect();
        Err(if near.is_empty() {
            crate::i18n::tr_args("play.setblock.unknown", &[("name", word)])
        } else {
            let names = near.join(&crate::i18n::tr("desk.cmd.list_sep"));
            crate::i18n::tr_args(
                "play.setblock.unknown_near",
                &[("name", word), ("names", &names)],
            )
        })
    }
}
