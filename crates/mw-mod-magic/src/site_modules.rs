//! 站点模块（存储终端、注谐台、仪式祭台、熬釜、蒸馏器、研究台、谐质网络）与各自绑定的方块名，供站点宿主装入。

use crate::{
    BrewCauldron, EssenceFurnace, EssenceNet, HerbDistillery, InfusionTable, RiteAltar,
    SlowTransmuter, TeamResearch, ALTAR_ID, BREW_ID, DISTILL_ID, FURNACE_ID, RESEARCH_ID, STORE_ID,
    TABLE_ID, TRANSMUTE_ID,
};
use mw_runtime::{BuildError, Builder, Module};

/// 研究台方块的占位站点模块。
pub struct ResearchSiteModule;
impl Module for ResearchSiteModule {
    fn id(&self) -> &'static str {
        crate::DESK_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(mw_runtime::sites::Sites::<crate::ResearchDesk>::new(
            b.seed(),
        ))
    }
}

/// 一级与二级注谐台方块。
pub const TABLE_BLOCKS: [&str; 2] = ["base:infusion_table_t1", "base:infusion_table_t2"];

/// 析谐炉方块。
pub const FURNACE_BLOCK: &str = "base:essence_furnace";

/// 研究台方块。
pub const RESEARCH_BLOCK: &str = "base:research_desk";

/// 谐质存储终端方块。
pub const STORE_BLOCK: &str = "base:essence_terminal";

/// 药草蒸馏器方块。
pub const DISTILL_BLOCK: &str = "base:herb_distillery";

/// 熬釜方块。
pub const BREW_BLOCK: &str = "base:brew_cauldron";

/// 转换口、供给口、导入口、导出口方块，放置参数依次为 `converter`、`supply`、`import`、`export`。
pub const PORT_BLOCKS: [(&str, &str); 4] = [
    ("base:essence_converter", "converter"),
    ("base:essence_supply_port", "supply"),
    ("base:essence_import_port", "import"),
    ("base:essence_export_port", "export"),
];

/// 缓转台方块。
pub const TRANSMUTER_BLOCK: &str = "base:slow_transmuter";

/// 普通、加固、高密度谐罐方块，放置参数依次为 `tank`、`tank_reinforced`、`tank_dense`。
pub const TANK_BLOCKS: [(&str, &str); 3] = [
    ("base:essence_tank", "tank"),
    ("base:essence_tank_reinforced", "tank_reinforced"),
    ("base:essence_tank_dense", "tank_dense"),
];

/// 谐质管与谐质泵方块，放置参数依次为 `pipe`、`pump`。
pub const PIPE_BLOCKS: [(&str, &str); 2] =
    [("base:essence_pipe", "pipe"), ("base:essence_pump", "pump")];

/// 自动谐工作台方块，放置参数 `bench`。
pub const BENCH_BLOCK: &str = "base:essence_auto_workbench";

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
        reg.ids(
            "block",
            std::iter::once(STORE_BLOCK)
                .chain(PORT_BLOCKS.map(|(b, _)| b))
                .chain(TANK_BLOCKS.map(|(b, _)| b))
                .chain(PIPE_BLOCKS.map(|(b, _)| b))
                .chain([BENCH_BLOCK])
                .map(str::to_owned),
        )?;
        b.system(EssenceNet::default())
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

/// 药草蒸馏器站点模块，供站点宿主装入。
pub struct DistillModule;
impl Module for DistillModule {
    fn id(&self) -> &'static str {
        DISTILL_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [DISTILL_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<HerbDistillery>::new(b.seed()))
    }
}

/// 缓转台站点模块，供站点宿主装入。
pub struct SlowTransmuterModule;
impl Module for SlowTransmuterModule {
    fn id(&self) -> &'static str {
        TRANSMUTE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [TRANSMUTER_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<SlowTransmuter>::new(b.seed()))
    }
}

/// 团队研究模块（研究台方块只是入口），供宿主装入。
pub struct ResearchDeskModule;
impl Module for ResearchDeskModule {
    fn id(&self) -> &'static str {
        RESEARCH_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [RESEARCH_BLOCK.to_owned()])?;
        b.system(TeamResearch::default())
    }
}

/// 析谐炉站点模块，供站点宿主装入。
pub struct FurnaceModule;
impl Module for FurnaceModule {
    fn id(&self) -> &'static str {
        FURNACE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [FURNACE_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<EssenceFurnace>::new(b.seed()))
    }
}

/// 注谐机械臂方块。
pub const ARM_BLOCK: &str = "base:infusion_arm_t1";

/// 注谐机械臂站点模块，供站点宿主装入。
pub struct InfusionArmModule;
impl Module for InfusionArmModule {
    fn id(&self) -> &'static str {
        crate::ARM_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [ARM_BLOCK.to_owned()])?;
        b.system(mw_runtime::sites::Sites::<crate::InfusionArm>::new(
            b.seed(),
        ))
    }
}

/// 各小型发生器方块与放置参数。
pub const GENERATOR_BLOCKS: [(&str, &str); 7] = [
    ("base:ash_burner", "ash"),
    ("base:chaff_burner", "chaff"),
    ("base:slag_stack", "slag"),
    ("base:compost_burner", "compost"),
    ("base:leaf_burner", "leaf"),
    ("base:decay_stack", "decay"),
    ("base:thermal_pile", "thermal"),
];

/// 小型发生器站点模块，供站点宿主装入。
pub struct FlowerGeneratorModule;
impl Module for FlowerGeneratorModule {
    fn id(&self) -> &'static str {
        crate::GENERATOR_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", GENERATOR_BLOCKS.map(|(b, _)| b.to_owned()))?;
        b.system(mw_runtime::sites::Sites::<crate::FlowerGenerator>::new(
            b.seed(),
        ))
    }
}

/// 充谐台方块。
pub const CHARGER_BLOCK: &str = "base:essence_charger";

/// 充谐台站点模块，供站点宿主装入。
pub struct ChargerModule;
impl Module for ChargerModule {
    fn id(&self) -> &'static str {
        crate::CHARGER_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", std::iter::once(CHARGER_BLOCK.to_owned()))?;
        b.system(mw_runtime::sites::Sites::<crate::ChargerView>::new(
            b.seed(),
        ))
    }
}

/// 缝纫台方块。方块本身由魔法分片登记，这里只绑站点。
pub const SEWING_BLOCK: &str = "base:sewing_table";

/// 缝纫台站点模块，供站点宿主装入。
pub struct SewingModule;
impl Module for SewingModule {
    fn id(&self) -> &'static str {
        crate::SEWING_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(mw_runtime::sites::Sites::<crate::SewingView>::new(b.seed()))
    }
}

/// 富集台方块。方块本身由魔法分片登记，这里只绑站点。
pub const ENRICH_BLOCK: &str = "base:enrich_table";

/// 富集台站点模块，供站点宿主装入。
pub struct EnrichModule;
impl Module for EnrichModule {
    fn id(&self) -> &'static str {
        crate::ENRICH_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        b.system(mw_runtime::sites::Sites::<crate::EnrichView>::new(b.seed()))
    }
}
