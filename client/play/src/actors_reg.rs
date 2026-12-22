//! 底座与玩法包生物种类的装配辅助：种类名按登记顺序编号，规格与渲染方块按名称查。

use crate::actors::{WANDERER_KIND, WANDERER_SPEC, WANDERER_TILE_BLOCK};
use crate::pack::{ActorTypeReg, GameplayPack};
use mw_runtime::ActorSpec;
use std::collections::BTreeMap;

pub(crate) struct BuiltActors {
    /// 种类名与规格，按名称排序：新世界的名称表编号与旧注册表冻结后的编号相同，存档字节不变。
    pub kinds: Vec<(String, ActorSpec)>,
    pub tile_blocks: BTreeMap<String, String>,
}

pub(crate) fn build_registry(packs: &[Box<dyn GameplayPack>]) -> Result<BuiltActors, String> {
    let mut regs = vec![ActorTypeReg {
        kind: WANDERER_KIND,
        spec: WANDERER_SPEC,
        tile_block: WANDERER_TILE_BLOCK,
    }];
    regs.push(ActorTypeReg {
        kind: crate::vehicles::BOAT_KIND,
        spec: crate::vehicles::BOAT_SPEC,
        tile_block: crate::vehicles::BOAT_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::vehicles::CART_KIND,
        spec: crate::vehicles::CART_SPEC,
        tile_block: crate::vehicles::CART_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::village::VILLAGER_KIND,
        spec: crate::village::VILLAGER_SPEC,
        tile_block: crate::village::VILLAGER_TILE,
    });
    regs.push(ActorTypeReg {
        kind: crate::vehicles::MOUNT_KIND,
        spec: crate::vehicles::MOUNT_SPEC,
        tile_block: crate::vehicles::MOUNT_TILE,
    });
    for pack in packs {
        regs.extend(pack.register_actors());
    }
    let mut kinds: Vec<(String, ActorSpec)> = Vec::new();
    let mut tile_blocks = BTreeMap::new();
    for reg in regs {
        if kinds.iter().any(|(k, _)| k == reg.kind) {
            return Err(format!("登记生物种类失败：重复的种类 {}", reg.kind));
        }
        kinds.push((reg.kind.to_owned(), reg.spec));
        tile_blocks.insert(reg.kind.to_owned(), reg.tile_block.to_owned());
    }
    kinds.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(BuiltActors { kinds, tile_blocks })
}
