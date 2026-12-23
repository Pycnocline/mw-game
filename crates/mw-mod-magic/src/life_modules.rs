//! 生质反应釜与祭坛核心的站点模块和它们绑定的方块。

use crate::{LifeCore, LifeReactor, CORE_ID, REACTOR_ID};
use mw_runtime::{BuildError, Builder, Module};

/// 生质反应釜方块。
pub const REACTOR_BLOCK: &str = "base:life_reactor";

/// 一级、二级生质祭坛核心方块，放置参数依次为 `1`、`2`。
pub const CORE_BLOCKS: [&str; 2] = ["base:life_altar_core_t1", "base:life_altar_core_t2"];

/// 生质反应釜站点模块，供站点宿主装入。
pub struct LifeReactorModule;

impl Module for LifeReactorModule {
    fn id(&self) -> &'static str {
        REACTOR_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [REACTOR_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<LifeReactor>::new(b.seed()))
    }
}

/// 生质祭坛核心站点模块，供站点宿主装入。
pub struct LifeCoreModule;

impl Module for LifeCoreModule {
    fn id(&self) -> &'static str {
        CORE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", CORE_BLOCKS.map(str::to_owned))?;
        b.system(mw_runtime::sites::Sites::<LifeCore>::new(b.seed()))
    }
}
