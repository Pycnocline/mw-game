//! 方块状态包的内容声明：把门、活板、栅栏门、卷帘与布帘的占位整格方块换成可开合的薄板，另把家具、奖杯台、走道件与灯具换成真实外形，
//! 并在末尾追加“开”状态方块。关状态沿用占位阶段的编号，已有编号不变；形状由资源包的 `parts` 给出。

use crate::registry::{BlockStage, PackContent};
use mw_mod_blocks::{find, has_collision, open_name, Phase, OPENABLES, SALOON_KEY, SHAPED};
use mw_world::{BlockRegistry, Registry};

/// 方块状态包。
pub(crate) struct Blocks;

impl PackContent for Blocks {
    fn register_blocks_at(&self, stage: BlockStage, registry: &mut Registry) -> Result<(), String> {
        if stage != BlockStage::Tail {
            return Ok(());
        }
        // 先改关状态：不再遮挡邻格、可右键使用；布帘不挡路。
        for o in OPENABLES {
            let Some(id) = registry.lookup(&format!("base:{}", o.key)) else {
                continue;
            };
            let solid = has_collision(&o);
            registry.update(id, |d| {
                d.opaque = false;
                d.usable = true;
                d.solid = solid;
            })?;
        }
        // 半高摆门没有状态，也不挡路，只改外形。
        if let Some(id) = registry.lookup(&format!("base:{SALOON_KEY}")) {
            registry.update(id, |d| {
                d.opaque = false;
                d.solid = false;
            })?;
        }
        // 家具、奖杯台、走道件与灯具只换外形：不再遮挡邻格，贴墙件与吸顶灯不挡路。
        for sh in SHAPED {
            let Some(id) = registry.lookup(&format!("base:{}", sh.key)) else {
                continue;
            };
            registry.update(id, |d| {
                d.opaque = false;
                d.solid = sh.solid;
            })?;
        }
        // 再在末尾追加“开”状态：纹理槽与关状态相同。
        for o in OPENABLES {
            let Some(closed) = registry
                .lookup(&format!("base:{}", o.key))
                .and_then(|id| registry.def(id).cloned())
            else {
                continue;
            };
            let name = open_name(o.key);
            if registry.lookup(&name).is_some() {
                continue;
            }
            debug_assert_eq!(find(&name).map(|(_, p)| p), Some(Phase::Open));
            let mut def = closed;
            def.name = name;
            registry.register(def)?;
        }
        Ok(())
    }
}
