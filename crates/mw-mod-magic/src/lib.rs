//! 成分锅与仪式的宿主接口。物品成分、配方和摆放由宿主校验，玩家不直接填写配方。
//!
//! `brew rigid 20 flow 12` 投入一件物品的完整成分表，锅在规则时长后入账。
//! `rite 配方名 法阵半径 最低阶 罐距 加工毫秒 rigid 8 flow 2` 依次提供配方需求。
//! 未集齐时保留已经投入的成分，等待锅再次出料。集齐后按供料速率和加工时间预约。
//! 完成时只增加该配方的可领份数，`collect 配方名` 每次领取一份。
#![warn(missing_docs)]
#![deny(missing_docs)]
#![forbid(unsafe_code)]
mod altar_field;
mod altar_rites;
mod altar_view;
mod arm;
mod base_spectra;
mod brew;
mod charger;
mod charm;
mod codec;
mod desk;
mod distill;
mod enrich;
mod furnace;
mod gate_rules;
mod gates;
mod gear;
mod gear_codec;
mod generator;
mod generator_kind;
mod generator_view;
mod intent;
mod life_codec;
mod life_core;
mod life_modules;
mod life_parts;
mod life_reactor;
mod life_view;
mod manifest;
mod net;
mod net_attach;
mod net_bench;
mod net_bench_codec;
mod net_codec;
mod net_pipe;
mod net_port;
mod net_tank;
mod net_view;
mod out_tray;
mod pot;
mod research;
mod research_codec;
mod rite_altar;
mod rite_codec;
mod sewing;
mod site_modules;
mod store;
mod store_codec;
mod table;
mod table_codec;
mod table_craft;
mod transmute;
mod tuning;

pub use altar_view::AltarView;
pub use arm::{ArmView, InfusionArm, ARM_ID};
pub use brew::{BrewCauldron, BrewView, BREW_ID};
pub use charger::{ChargerView, CHARGER_ID};
pub use charm::{NourishCharm, ShieldCharm};
pub use desk::{ResearchDesk, DESK_ID};
pub use distill::{DistillView, HerbDistillery, DISTILL_ID};
pub use enrich::{EnrichView, ENRICH_ID, ENRICH_ORES};
pub use furnace::{EssenceFurnace, FurnaceView, FURNACE_ID};
pub use gates::{required_research, UNLOCKS};
pub use gear::{MagicGear, MagicGearModule, PlayerGear, GEAR_ID};
pub use generator::{FlowerGenerator, GENERATOR_ID};
pub use generator_kind::{GeneratorKind, ASH_ENERGY, DECAY_CAP, GENERATOR_FUEL_CAP};
pub use generator_view::GeneratorView;
pub use intent::{base_material_items, translate_intent};
pub use life_core::{LifeCore, CORE_ID, LIFE_RECIPES};
pub use life_modules::{LifeCoreModule, LifeReactorModule, CORE_BLOCKS, REACTOR_BLOCK};
pub use life_reactor::{LifeReactor, ReactorView, REACTOR_ID};
pub use life_view::CoreView;
pub use manifest::MANIFEST;
pub use net::EssenceNet;
pub use net_bench::BenchStage;
pub use net_pipe::Dir;
pub use net_port::PortKind;
pub use net_tank::TankKind;
pub use net_view::{BenchView, CraftOrder, NetView, PortView, TankView};
pub use out_tray::OutTray;
pub use pot::{Brew, MagicModule, MagicSnapshot, RiteFinished, Ritual, MAGIC_ID};
pub use research::{research_need, TeamResearch, RESEARCH_ID};
pub use rite_altar::{RiteAltar, ALTAR_ID};
pub use sewing::{SewingView, SEWING_ID};
pub use site_modules::{
    BrewCauldronModule, DistillModule, EssenceStoreModule, FlowerGeneratorModule, FurnaceModule,
    InfusionArmModule, InfusionTableModule, ResearchDeskModule, ResearchSiteModule,
    RiteAltarModule, SlowTransmuterModule, ALTAR_BLOCK, ARM_BLOCK, BENCH_BLOCK, BREW_BLOCK,
    DISTILL_BLOCK, FURNACE_BLOCK, GENERATOR_BLOCKS, PIPE_BLOCKS, PORT_BLOCKS, RESEARCH_BLOCK,
    STORE_BLOCK, TABLE_BLOCKS, TANK_BLOCKS, TRANSMUTER_BLOCK,
};
pub use site_modules::{ChargerModule, CHARGER_BLOCK};
pub use site_modules::{EnrichModule, SewingModule, ENRICH_BLOCK, SEWING_BLOCK};
pub use store::{EssenceStore, StoreView, STORE_ID};
pub use store_codec::kind_key;
pub use table::{InfusionTable, TableView, TABLE_ID};
pub use table_craft::{recipe_ingredients, stability_of, INFUSION_RECIPES};
pub use transmute::{SlowTransmuter, TransmuteView, TRANSMUTE_ID};
pub use tuning::{
    CHARGER_CAP, DISTILL_HERB_CAP, DISTILL_WATER_CAP_ML, LINK_RANGE, MAX_CELLS, MAX_OFFERING_KINDS,
    MAX_SAMPLES, PORT_BUFFER, RESEARCH_NEEDS, TABLE_TANK_T1, TABLE_TANK_T2,
};
