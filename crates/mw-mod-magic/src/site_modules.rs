//! 站点模块（存储终端、注谐台、仪式祭台、熬釜、研究台）与各自绑定的方块名，供站点宿主装入。

use crate::{
    BrewCauldron, EssenceStore, InfusionTable, ResearchDesk, RiteAltar, ALTAR_ID, BREW_ID,
    RESEARCH_ID, STORE_ID, TABLE_ID,
};
use mw_runtime::{BuildError, Builder, Module};

/// 一级与二级注谐台方块。
pub const TABLE_BLOCKS: [&str; 2] = ["base:infusion_table_t1", "base:infusion_table_t2"];

/// 研究台方块。
pub const RESEARCH_BLOCK: &str = "base:research_desk";

/// 谐质存储终端方块。
pub const STORE_BLOCK: &str = "base:essence_terminal";

/// 熬釜方块。
pub const BREW_BLOCK: &str = "base:brew_cauldron";

/// 仪式祭台方块。
pub const ALTAR_BLOCK: &str = "base:ritual_altar";

/// 谐质存储终端站点模块，供站点宿主装入。
pub struct EssenceStoreModule;
impl Module for EssenceStoreModule {
    fn id(&self) -> &'static str {
        STORE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [STORE_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<EssenceStore>::new(b.seed()))
    }
}

/// 注谐台站点模块，供站点宿主装入。
pub struct InfusionTableModule;
impl Module for InfusionTableModule {
    fn id(&self) -> &'static str {
        TABLE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", TABLE_BLOCKS.map(str::to_owned))?;
        b.system(mw_runtime::sites::Sites::<InfusionTable>::new(b.seed()))
    }
}

/// 仪式祭台站点模块，供站点宿主装入。
pub struct RiteAltarModule;
impl Module for RiteAltarModule {
    fn id(&self) -> &'static str {
        ALTAR_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [ALTAR_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<RiteAltar>::new(b.seed()))
    }
}

/// 熬釜站点模块，供站点宿主装入。
pub struct BrewCauldronModule;
impl Module for BrewCauldronModule {
    fn id(&self) -> &'static str {
        BREW_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [BREW_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<BrewCauldron>::new(b.seed()))
    }
}

/// 研究台站点模块，供站点宿主装入。
pub struct ResearchDeskModule;
impl Module for ResearchDeskModule {
    fn id(&self) -> &'static str {
        RESEARCH_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [RESEARCH_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<ResearchDesk>::new(b.seed()))
    }
}
