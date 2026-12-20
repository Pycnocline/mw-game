//! 方块表与物品/配方表的按包装配：默认特性下保持原有顺序，关闭特性时只装底座沙盒。

use crate::pack::GameplayPack;
use mw_items::{Catalog, DataError, ItemRegistry, RecipeRegistry};
use mw_scene::voxel::models::Models;
use mw_world::{BlockRegistry, Registry};
use mw_worldgen::Palette;

/// 按当前编译特性装配物品与配方表。桌面端、工场与界面应共用此入口。
pub fn default_items() -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let (cfg, _, _) =
        crate::pack_manifest::prepare_pack_config(Default::default()).map_err(DataError)?;
    build_catalog(cfg.enable_factory, cfg.enable_vault, &cfg.packs)
}

/// 按运行期开关和额外玩法包装配物品与配方表。
pub(crate) fn build_catalog(
    enable_factory: bool,
    enable_vault: bool,
    packs: &[Box<dyn GameplayPack>],
) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let mut catalog = Catalog::default();
    fill_base(&mut catalog, enable_factory, enable_vault, packs)?;
    // 工业分片物品与机器配方接在全部旧物品之后，旧编号不变；分片配方引用的物品以此前的表为准。
    #[cfg(feature = "factory")]
    if enable_factory {
        let mut probe = Catalog::default();
        fill_base(&mut probe, enable_factory, enable_vault, packs)?;
        let known = probe.build()?.0;
        mw_content::shard_items::append_shard_items(
            &mut catalog,
            &known,
            mw_content::shard_items::INDUSTRY_GROUPS,
        )?;
    }
    catalog.build()
}

/// 沙盒、工厂、库网与各玩法包的物品和配方，按历史顺序追加。
fn fill_base(
    catalog: &mut Catalog,
    enable_factory: bool,
    enable_vault: bool,
    packs: &[Box<dyn GameplayPack>],
) -> Result<(), DataError> {
    mw_sandbox::append_items(catalog)?;
    #[cfg(feature = "factory")]
    if enable_factory {
        mw_content::append_region_items(catalog)?;
        mw_machine::append_items(catalog)?;
    }
    #[cfg(not(feature = "factory"))]
    let _ = enable_factory;
    #[cfg(feature = "vault")]
    if enable_vault {
        mw_vault::append_items(catalog)?;
    }
    #[cfg(not(feature = "vault"))]
    let _ = enable_vault;
    // 旧版数字物品槽依赖宿主扩展在前、农耕、畜牧、战斗依次在后的登记顺序。
    // 只固定这三组内置物品，扩展间的相对顺序仍按依赖计划。
    const LEGACY_IDS: &[&str] = &[
        #[cfg(feature = "farm")]
        crate::packs::FARM_PACK_ID,
        #[cfg(feature = "husbandry")]
        crate::packs::HUSBANDRY_PACK_ID,
        #[cfg(feature = "combat")]
        crate::packs::COMBAT_PACK_ID,
    ];
    let mut declarations: Vec<_> = packs.iter().collect();
    declarations.sort_by_key(|p| LEGACY_IDS.iter().position(|&id| id == p.id()));
    for pack in declarations {
        pack.register_items(catalog)?;
    }
    Ok(())
}

/// 返回方块表、按需带稀有矿的调色板，以及地形方块的结束编号。
pub(crate) fn build_with(
    models: &Models,
    enable_factory: bool,
    enable_vault: bool,
    packs: &[Box<dyn GameplayPack>],
) -> Result<(Registry, Palette, u32), String> {
    let mut registry = Registry::new();
    let palette = Palette::register(&mut registry)?;
    let terrain_end = registry.len() as u32;
    #[cfg_attr(not(feature = "factory"), allow(unused_mut))]
    let mut registered_factory = false;
    #[cfg(feature = "factory")]
    if enable_factory {
        mw_machine::register_machine_blocks(&mut registry)?;
        registered_factory = true;
    }
    #[cfg(not(feature = "factory"))]
    let _ = enable_factory;
    if !registered_factory {
        mw_sandbox::blocks::register_basic_blocks(&mut registry)?;
    }
    #[cfg_attr(not(feature = "vault"), allow(unused_mut))]
    let mut registered_vault = false;
    #[cfg(feature = "vault")]
    if enable_vault {
        mw_vault::register_vault_blocks(&mut registry)?;
        registered_vault = true;
    }
    #[cfg(not(feature = "vault"))]
    let _ = enable_vault;
    mw_sandbox::doors::register_door_blocks(&mut registry)?;
    mw_sandbox::bed::register_bed_block(&mut registry)?;
    #[cfg(feature = "factory")]
    if enable_factory {
        for name in mw_mod_structure::KILN_BLOCKS {
            registry.register(mw_world::BlockDef::solid(name, 0))?;
        }
    }
    for pack in packs {
        pack.register_blocks(&mut registry)?;
    }
    // 工业与电力机器壳接在现有全部方块之后，旧存档的方块编号不变。
    #[cfg(feature = "factory")]
    if enable_factory {
        mw_content::shard_blocks::register_shell_blocks(&mut registry)?;
        mw_content::logistics_blocks::register_logistics_blocks(&mut registry)?;
    }
    for name in crate::models::apply(&mut registry, models, registered_factory, registered_vault)? {
        eprintln!("资源包有模型但方块表没有：{name}");
    }
    #[cfg(feature = "vault")]
    let palette = if enable_vault {
        palette.with_rare_ores(mw_vault::vault_ores(&registry)?)
    } else {
        palette
    };
    Ok((registry, palette, terrain_end))
}
