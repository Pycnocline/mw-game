//! 物理推进产生的方块掉落结算：普通支撑破坏与树叶自然枯萎。
//!
//! 需剪刀完整回收的植物失去支撑时只按普通清理掉纤维与概率副产物，绝不绕过工具要求；
//! 自然枯萎的树叶只按坐标结算一次树苗概率掉落，不掉树叶本体。

use crate::dropped::Dropped;
use crate::production::Frame;
use mw_items::ItemRegistry;
use mw_world::{BlockId, BlockPos, BlockRegistry};

impl Frame<'_> {
    /// 碎掉的方块变成物品，门和床的另一半一起拆。
    pub(super) fn drop_broken(
        &mut self,
        items: &ItemRegistry,
        broken: impl IntoIterator<Item = (BlockPos, BlockId)>,
    ) -> Vec<Dropped> {
        let world = self.streamer.world_mut();
        let mut drops = Vec::new();
        for (at, block) in broken {
            crate::doors::break_door_partner(world, self.registry, at, block);
            crate::beds::break_partner(world, self.registry, at, block);
            if let Some(def) = self.registry.def(block) {
                if mw_sandbox::mapping::is_no_drop(&def.name) {
                    continue;
                }
                if mw_sandbox::mapping::is_shears_harvest(&def.name) {
                    let mut out = Vec::new();
                    if let Some(id) =
                        mw_sandbox::mapping::clear_drop(items, &def.name).and_then(|k| items.id(k))
                    {
                        out.push((id.0, 1));
                    }
                    if let Some(id) =
                        mw_sandbox::mapping::bonus_drop(items, &def.name, [at.x, at.y, at.z])
                            .and_then(|k| items.id(k))
                    {
                        out.push((id.0, 1));
                    }
                    if !out.is_empty() {
                        drops.push(Dropped {
                            pos: at,
                            items: out,
                            fluids: Vec::new(),
                        });
                    }
                    continue;
                }
            }
            if let Some(item) = self.bindings.item_of(block) {
                drops.push(Dropped {
                    pos: at,
                    items: vec![(item.0, 1)],
                    fluids: Vec::new(),
                });
            }
        }
        drops
    }

    /// 自然枯萎的树叶：按坐标只结算一次树苗概率掉落，不掉树叶本体。
    pub(super) fn drop_decayed(
        &self,
        items: &ItemRegistry,
        decayed: impl IntoIterator<Item = (BlockPos, BlockId)>,
    ) -> Vec<Dropped> {
        let mut drops = Vec::new();
        for (at, block) in decayed {
            let Some(def) = self.registry.def(block) else {
                continue;
            };
            if let Some(id) = mw_sandbox::mapping::bonus_drop(items, &def.name, [at.x, at.y, at.z])
                .and_then(|k| items.id(k))
            {
                drops.push(Dropped {
                    pos: at,
                    items: vec![(id.0, 1)],
                    fluids: Vec::new(),
                });
            }
        }
        drops
    }
}
