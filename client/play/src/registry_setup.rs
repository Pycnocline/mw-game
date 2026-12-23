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
    build_catalog(cfg.enable_factory, cfg.enable_vault, &cfg.packs, &[])
}

/// 配方查询用的机器等级与流体配方。
#[cfg(feature = "factory")]
pub fn station_book() -> Result<mw_items::StationBook, String> {
    mw_content::station_book().map_err(|e| e.to_string())
}

/// 按运行期开关和额外玩法包装配物品与配方表。`order` 是存档记下的物品顺序。
pub(crate) fn build_catalog(
    enable_factory: bool,
    enable_vault: bool,
    packs: &[Box<dyn GameplayPack>],
    order: &[String],
) -> Result<(ItemRegistry, RecipeRegistry), DataError> {
    let mut catalog = Catalog::default();
    fill_base(&mut catalog, enable_factory, enable_vault, packs)?;
    // 工业分片物品与机器配方接在全部旧物品之后，旧编号不变；分片配方引用的物品以此前的表为准。
    #[cfg(feature = "factory")]
    if enable_factory {
        let known = catalog.items_so_far()?;
        let plan = factory_plan(enable_factory, enable_vault);
        mw_packs::builtin().append_late_items(&plan, &mut catalog, &known)?;
        mw_voyage::blocks::append_items(&mut catalog)?;
    }
    catalog.build_ordered(order)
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
    if enable_factory || enable_vault {
        // 工厂线与库网的物品由共享注册表按“机器、库网”的历史顺序追加。
        mw_packs::builtin().append_items(&factory_plan(enable_factory, enable_vault), catalog)?;
    }
    #[cfg(not(feature = "factory"))]
    let _ = (enable_factory, enable_vault);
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
        registered_factory = true;
    }
    #[cfg(feature = "factory")]
    let plan = factory_plan(enable_factory, enable_vault);
    #[cfg(feature = "factory")]
    let packs_reg = mw_packs::builtin();
    // 机器与库网主体方块（编号在底座门、床之前）。
    #[cfg(feature = "factory")]
    let foundation_start = registry.len() as u32;
    #[cfg(feature = "factory")]
    packs_reg.register_blocks_at(&plan, mw_packs::BlockStage::Foundation, &mut registry)?;
    #[cfg(feature = "factory")]
    let foundation_end = registry.len() as u32;
    #[cfg(not(feature = "factory"))]
    let _ = enable_factory;
    if !registered_factory {
        mw_sandbox::blocks::register_basic_blocks(&mut registry)?;
    }
    #[cfg_attr(not(feature = "vault"), allow(unused_mut))]
    let mut registered_vault = false;
    #[cfg(feature = "vault")]
    if enable_vault {
        registered_vault = true;
    }
    #[cfg(not(feature = "vault"))]
    let _ = enable_vault;
    mw_sandbox::doors::register_door_blocks(&mut registry)?;
    mw_sandbox::bed::register_bed_block(&mut registry)?;
    mw_sandbox::charge::register_charge_blocks(&mut registry)?;
    mw_sandbox::hopper::register_hopper_blocks(&mut registry)?;
    mw_sandbox::crafter::register_crafter_block(&mut registry)?;
    mw_sandbox::construction::register_construction_blocks(&mut registry)?;
    mw_sandbox::rail::register_rail_blocks(&mut registry)?;
    mw_circuit::register_blocks(&mut registry)?;
    mw_sandbox::campfire::register_campfire_blocks(&mut registry)?;
    mw_sandbox::casting_bed::register_casting_blocks(&mut registry)?;
    #[cfg(feature = "factory")]
    packs_reg.register_blocks_at(&plan, mw_packs::BlockStage::Structures, &mut registry)?;
    for pack in packs {
        pack.register_blocks(&mut registry)?;
    }
    // 工业与电力机器壳接在现有全部方块之后，旧存档的方块编号不变。
    #[cfg(feature = "factory")]
    let tail_start = registry.len() as u32;
    #[cfg(feature = "factory")]
    packs_reg.register_blocks_at(&plan, mw_packs::BlockStage::Tail, &mut registry)?;
    #[cfg(feature = "factory")]
    let tail_end = registry.len() as u32;
    // 远行方块排在最后，前面的编号都不动。
    #[cfg(feature = "factory")]
    if enable_factory {
        mw_voyage::blocks::register_blocks(&mut registry)?;
    }
    // 铭刻附魔设施与典籍书架追加在末尾，不扰动既有方块编号。
    mw_sandbox::enchant::register_enchant_blocks(&mut registry)?;
    for name in crate::models::apply(&mut registry, models, registered_factory, registered_vault)? {
        eprintln!("资源包有模型但方块表没有：{name}");
    }
    #[cfg(feature = "factory")]
    crate::models::link_machines(
        &mut registry,
        &[foundation_start..foundation_end, tail_start..tail_end],
    )?;
    #[cfg(feature = "vault")]
    crate::models::link_vault_lines(&mut registry)?;
    #[cfg(feature = "vault")]
    let palette = if enable_vault {
        palette.with_rare_ores(mw_vault::vault_ores(&registry)?)
    } else {
        palette
    };
    Ok((registry, palette, terrain_end))
}

/// 按装配计划生成单机与独服共用的冻结物理注册表（底座默认材质 + 计划内包声明）。
pub fn physics_registry(
    plan: &mw_runtime::PackPlan,
) -> Result<mw_physics::PhysicsRegistry, String> {
    mw_packs::builtin()
        .build_physics_registry(plan)
        .map_err(|e| e.to_string())
}

/// 按装配计划与额外挂载的 [`GameplayPack`] 生成冻结物理注册表。
pub fn build_physics_with(
    plan: &mw_runtime::PackPlan,
    packs: &[Box<dyn GameplayPack>],
) -> Result<mw_physics::PhysicsRegistry, String> {
    let mut builder = mw_physics::PhysicsRegistryBuilder::with_defaults();
    let builtin = mw_packs::builtin();
    for manifest in &plan.ordered {
        let deps = manifest.deps.iter().map(|d| d.id.to_owned());
        builder.with_pack_deps(manifest.id, deps);
        if let Some(entry) = builtin.get(manifest.id) {
            mw_packs::apply_pack_physics(&mut builder, manifest.id, entry.content.physics())
                .map_err(|e| e.to_string())?;
        }
    }
    for pack in packs {
        let source_pack = if let Some(manifest) = pack.manifest() {
            let deps = manifest.deps.iter().map(|d| d.id.to_owned());
            builder.with_pack_deps(manifest.id, deps);
            if builtin.get(manifest.id).is_some() && plan.contains(manifest.id) {
                continue;
            }
            manifest.id
        } else {
            pack.id()
        };
        mw_packs::apply_pack_physics(&mut builder, source_pack, pack.physics())
            .map_err(|e| e.to_string())?;
    }
    builder.freeze().map_err(|e| e.to_string())
}

/// 工厂线（及库网）在注册表里的装配计划；两者都是静态清单，不做依赖解析。
#[cfg(feature = "factory")]
pub(crate) fn factory_plan(enable_factory: bool, enable_vault: bool) -> mw_runtime::PackPlan {
    // 终局与魔法随工厂开关一起装配：它们的分片物品与占位方块接在工业分片之后。
    const FACTORY: [&str; 8] = [
        "machine",
        "logistics",
        "structure",
        "power",
        "fluidfield",
        "endgame",
        "magic",
        "blocks",
    ];
    let ordered = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| match m.id {
            "vault" => enable_vault,
            id => enable_factory && FACTORY.contains(&id),
        })
        .collect();
    mw_runtime::PackPlan { ordered }
}
