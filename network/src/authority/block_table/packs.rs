//! 全部玩法包方块的完整定义。
//!
//! 存档只记名称，`reference` 只含底座方块，机器这类只有名称的方块在那里查不到。载具要知道它们多重、
//! 能不能右键打开、朝哪边，在这里按名称查。

use anyhow::{anyhow, Result};
use mw_packs::BlockStage;
use mw_runtime::PackPlan;
use mw_world::Registry;
use std::sync::LazyLock;

static PACKS: LazyLock<Result<Registry, String>> = LazyLock::new(|| {
    let packs = mw_packs::builtin();
    let ordered = packs.manifests();
    let plan = PackPlan { ordered };
    let mut out = Registry::new();
    for stage in [
        BlockStage::Foundation,
        BlockStage::Structures,
        BlockStage::Packs,
        BlockStage::Tail,
    ] {
        packs.register_blocks_at(&plan, stage, &mut out)?;
    }
    Ok(out)
});

/// 开服时在旁边先建好：现建要不少时间，等到有人第一次出发才建，会把整个服务器卡住一下。
pub(in crate::authority) fn warm_packs() {
    std::thread::spawn(|| LazyLock::force(&PACKS).is_ok());
}

/// 名称到玩法包方块完整定义的登记表，第一次用到时建。编号与存档无关。
pub(in crate::authority) fn packs() -> Result<&'static Registry> {
    PACKS
        .as_ref()
        .map_err(|e| anyhow!("pack block registry: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::BlockRegistry;

    #[test]
    fn machines_have_their_full_definitions() {
        let all = packs().unwrap();
        for name in ["base:battery", "base:crusher_t4", "base:tank"] {
            let id = all.lookup(name).expect(name);
            assert!(all.is_usable(id), "{name}");
        }
    }
}
