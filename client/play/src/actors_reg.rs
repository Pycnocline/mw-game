//! 底座与玩法包生物种类的注册表装配辅助。

use crate::actors::{WANDERER_KIND, WANDERER_SPEC, WANDERER_TILE_BLOCK};
use crate::pack::{ActorTypeReg, GameplayPack};
use mw_runtime::{ActorSpec, Handle, Registry, RegistryBuilder, ACTOR_KIND};
use std::collections::BTreeMap;

pub(crate) struct BuiltActors {
    pub registry: Registry,
    pub wanderer: Handle,
    pub specs: BTreeMap<Handle, ActorSpec>,
    pub tile_blocks: BTreeMap<String, String>,
}

pub(crate) fn build_registry(packs: &[Box<dyn GameplayPack>]) -> Result<BuiltActors, String> {
    let mut regs = vec![ActorTypeReg {
        kind: WANDERER_KIND,
        spec: WANDERER_SPEC,
        tile_block: WANDERER_TILE_BLOCK,
    }];
    for pack in packs {
        regs.extend(pack.register_actors());
    }
    let mut builder = RegistryBuilder::default();
    builder.kind(ACTOR_KIND);
    builder
        .ids(ACTOR_KIND, regs.iter().map(|r| r.kind.to_owned()))
        .map_err(|e| format!("登记生物种类失败：{e:?}"))?;
    let registry = builder
        .freeze()
        .map_err(|e| format!("冻结生物注册表失败：{e:?}"))?;
    let (mut specs, mut tile_blocks) = (BTreeMap::new(), BTreeMap::new());
    for reg in regs {
        let handle = registry
            .handle(ACTOR_KIND, reg.kind)
            .ok_or_else(|| format!("缺少生物种类 {}", reg.kind))?;
        specs.insert(handle, reg.spec);
        tile_blocks.insert(reg.kind.to_owned(), reg.tile_block.to_owned());
    }
    let wanderer = registry
        .handle(ACTOR_KIND, WANDERER_KIND)
        .ok_or_else(|| "缺少底座生物种类".to_owned())?;
    Ok(BuiltActors {
        registry,
        wanderer,
        specs,
        tile_blocks,
    })
}
