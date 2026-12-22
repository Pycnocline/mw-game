//! 单机取芯：手持取芯钻右键矿根拿样本，规则与服务端同在 `mw-factory-host`。

use crate::game::VoxelGame;
use crate::survival::Survival;
use mw_items::ItemStack;
use mw_world::{BlockPos, BlockRegistry};

impl VoxelGame {
    /// 手里的东西在 `pos` 上能取到的样本键；不是取芯场合返回 `None`。
    pub(crate) fn core_sample_at(
        &self,
        pos: BlockPos,
        survival: Option<&Survival<'_>>,
    ) -> Option<String> {
        let s = survival?;
        let held = &s.items.get(s.inv.held()?.item).key;
        let def = self.registry.def(self.block(pos)?)?;
        mw_factory_host::core_sample(held, &def.name)
    }

    /// 右键矿根取样。返回这次右键是否已经用掉。
    pub(crate) fn use_core_drill(
        &mut self,
        pos: BlockPos,
        survival: Option<&mut Survival<'_>>,
        notices: &mut Vec<String>,
    ) -> bool {
        let Some(key) = self.core_sample_at(pos, survival.as_deref()) else {
            return false;
        };
        let Some(s) = survival else {
            return false;
        };
        let Some(item) = s.items.id(&key) else {
            return false;
        };
        let stack = ItemStack::new(item, mw_factory_host::CORE_SAMPLE_COUNT);
        let full = s.inv.give(s.items, stack).is_some();
        notices.push(crate::i18n::tr(if full {
            "play.core_sample.full"
        } else {
            "play.core_sample.taken"
        }));
        true
    }
}
