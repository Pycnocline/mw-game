//! 工厂线与库网经 `mw-packs` 注册表登记后，物品与方块编号必须与历史直接调用的顺序完全一致。
#![cfg(all(feature = "factory", feature = "vault"))]

mod pack_registry_blocks;

use mw_items::Catalog;
use mw_runtime::{resolve_packs, ENGINE_VERSION};
use mw_world::{BlockRegistry, Registry};

fn plan() -> mw_runtime::PackPlan {
    // 只取工厂线与库网；农耕等玩法包的顺序另有测试。
    let all: Vec<_> = mw_packs::builtin()
        .manifests()
        .into_iter()
        .filter(|m| !matches!(m.id, "farm" | "husbandry" | "combat"))
        .collect();
    resolve_packs(ENGINE_VERSION, &all).unwrap()
}

fn direct_base() -> Catalog {
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_content::append_region_items(&mut c).unwrap();
    mw_machine::append_items(&mut c).unwrap();
    mw_vault::append_items(&mut c).unwrap();
    c
}

fn via_base(plan: &mw_runtime::PackPlan) -> Catalog {
    let mut c = Catalog::default();
    mw_sandbox::append_items(&mut c).unwrap();
    mw_packs::builtin().append_items(plan, &mut c).unwrap();
    c
}

#[test]
fn item_order_matches_direct_calls() {
    let mut direct = direct_base();
    let known = direct_base().build().unwrap().0;
    mw_content::shard_items::append_shard_items(
        &mut direct,
        &known,
        mw_content::shard_items::INDUSTRY_GROUPS,
    )
    .unwrap();
    // 终局、魔法的分片物品接在工业分片之后，顺序与注册表一致（终局在前）。
    for groups in [
        mw_content::shard_items::ENDGAME_GROUPS,
        mw_content::shard_items::MAGIC_GROUPS,
    ] {
        mw_content::shard_extra::append_extra_items(&mut direct, &known, groups).unwrap();
        // 终局的机器配方紧跟终局物品，引用刚追加的物品。
        if groups.len() == mw_content::shard_items::ENDGAME_GROUPS.len() {
            mw_content::endgame_recipes::append_endgame_recipes(&mut direct).unwrap();
            mw_content::press_line_items::append_press_line(&mut direct).unwrap();
            mw_content::steelworks_items::append_steelworks(&mut direct).unwrap();
            mw_content::copperworks_items::append_copperworks(&mut direct).unwrap();
            mw_content::rig_stage_items::append_rig_stages(&mut direct).unwrap();
        }
    }

    // 魔法生存配方紧跟魔法分片物品。
    direct
        .append(
            r#"{"items":[]}"#,
            include_str!("../../../crates/mw-packs/data/magic_recipes.json"),
        )
        .unwrap();

    // 方块状态包的探头物品接在全部后期物品之后。
    mw_packs::camera::append_item(&mut direct).unwrap();
    // 湿海绵物品与烘干配方紧跟探头物品。
    direct
        .append(
            r#"{"items":[{"key":"wet_sponge","name":"湿海绵","category":"block","max_stack":64,"color":9474120}]}"#,
            r#"{"recipes":[{"id":"dry_sponge","station":"furnace","inputs":[{"item":"wet_sponge","count":1}],"time_ms":4000,"energy":0,"output":{"item":"sponge","count":1}}]}"#,
        )
        .unwrap();
    mw_packs::command_post::append_item(&mut direct).unwrap();
    mw_packs::rack::append_items(&mut direct).unwrap();
    mw_packs::vehicle::append_items(&mut direct).unwrap();

    let plan = plan();
    let mut via = via_base(&plan);
    let known = via_base(&plan).build().unwrap().0;
    mw_packs::builtin()
        .append_late_items(&plan, &mut via, &known)
        .unwrap();

    // 同频箱在所有历史分片之后追加，不为其增加配方。
    direct
        .append(
            r#"{"items":[{"key":"freq_chest","name":"同频箱","category":"device","color":3238053}]}"#,
            r#"{"recipes":[]}"#,
        )
        .unwrap();
    let (a, ar) = direct.build().unwrap();
    let (b, br) = via.build().unwrap();
    assert_eq!(a.len(), b.len());
    assert_eq!(ar.all().len(), br.all().len());
    let keys = |r: &mw_items::ItemRegistry| {
        (0..r.len())
            .map(|i| format!("{:?}", r.get(mw_items::ItemId(i as u32))))
            .collect::<Vec<_>>()
    };
    assert_eq!(keys(&a), keys(&b));
}

#[test]
fn block_order_matches_direct_calls() {
    let names = |r: &Registry| {
        (0..r.len())
            .map(|i| format!("{:?}", r.def(mw_world::BlockId(i as u32))))
            .collect::<Vec<_>>()
    };
    let mut direct = Registry::new();
    mw_machine::register_machine_blocks(&mut direct).unwrap();
    mw_vault::register_vault_blocks(&mut direct).unwrap();
    // 窑炉三种方块各占自己的贴图槽。
    let mut slots = direct.texture_slots();
    for n in mw_mod_structure::KILN_BLOCKS {
        let def = slots.solid(n, mw_world::TextureLayout::Faced).unwrap();
        direct.register(def).unwrap();
    }
    mw_content::shard_blocks::register_shell_blocks(&mut direct).unwrap();
    mw_content::shard_blocks::register_glow_twins(&mut direct).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut direct).unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut direct,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut direct,
        mw_content::shard_items::MAGIC_GROUPS,
    )
    .unwrap();
    pack_registry_blocks::register(&mut direct);

    use mw_packs::BlockStage::*;
    let (reg, plan) = (mw_packs::builtin(), plan());
    let mut via = Registry::new();
    reg.register_blocks_at(&plan, Foundation, &mut via).unwrap();
    reg.register_blocks_at(&plan, Structures, &mut via).unwrap();
    reg.register_blocks_at(&plan, Packs, &mut via).unwrap();
    reg.register_blocks_at(&plan, Tail, &mut via).unwrap();
    let mut chest = direct
        .texture_slots()
        .solid("base:freq_chest", mw_world::TextureLayout::Faced)
        .unwrap();
    chest.usable = true;
    direct.register(chest).unwrap();
    // 装配层收尾把有窗口的方块标为可右键使用（单独由 window_blocks 测试核对）。
    let windows = mw_content::shell_window_blocks().unwrap();
    direct.mark_usable(|n| windows.iter().any(|w| w == n) || mw_packs::has_site_page(n));
    assert_eq!(names(&direct), names(&via));
}

#[test]
fn only_planned_packs_contribute() {
    let reg = mw_packs::builtin();
    let empty = resolve_packs(ENGINE_VERSION, &[]).unwrap();
    let mut blocks = Registry::new();
    let base = blocks.len();
    reg.register_blocks_at(&empty, mw_packs::BlockStage::Foundation, &mut blocks)
        .unwrap();
    assert_eq!(blocks.len(), base);
}
