//! 迁移前的默认表来自 3653bfa 的 crates/mw-items/data。
//! 两个夹具分别按当时 builtin 的顺序连接普通表和库网表的原始行，仅压缩空白。
//! 对照端走独立的单文件读取路径，不调用多包组装或分段插入。

use mw_content::default_items;
use mw_items::{Catalog, ItemId, ItemRegistry, Kind, Recipe, RecipeRegistry};

fn recipe_signature(
    items: &ItemRegistry,
    r: &Recipe,
) -> (String, String, Vec<Option<String>>, String, u32) {
    let key = |id: ItemId| items.get(id).key.clone();
    let kind_keys = match &r.kind {
        Kind::Shapeless(xs) => xs.iter().map(|&id| Some(key(id))).collect(),
        Kind::Shaped { cells, .. } => cells.iter().map(|c| c.map(key)).collect(),
        Kind::Process { inputs, .. } => inputs
            .iter()
            .map(|s| Some(format!("{}:{}", key(s.item), s.count)))
            .collect(),
    };
    (
        r.id.clone(),
        r.station.clone(),
        kind_keys,
        key(r.output.item),
        r.output.count,
    )
}

fn is_dig_tool(id: &str) -> bool {
    id.ends_with("_axe") || id.ends_with("_shovel") || id == "fishing_rod"
}

#[test]
fn default_pack_retains_every_item_recipe_and_reverse_index() {
    // 终局与魔法分组新增物品 553，接在表尾，推导见 shard_extra 测试：item 条目 278 = 终局 98（33+21+8+13+11+12）加魔法 180（23 组逐组相加，组间无重复）；
    // block 条目的放置物品 275 = 终局 149（32+45+41+31）加魔法 126（129 个 block 减去玩法模块声明的 essence_pot 等 3 个）。
    const EXTRA: usize = (98 + 180) + (149 + 126);
    let original = ItemRegistry::from_json(include_str!("fixtures/legacy-items.json")).unwrap();
    let old_recipes =
        RecipeRegistry::from_json(&original, include_str!("fixtures/legacy-recipes.json")).unwrap();
    let (items, recipes) = default_items().unwrap();
    assert_eq!((original.len(), old_recipes.all().len()), (354, 260));
    assert_eq!(
        items.len(),
        original.len()
            // 代码追加的算力单元与漏斗、另外两项，以及钓鱼 3 件。
            + 7
            + (12 - 4 - 1) // 厂房方块 12 个，减旧控制器 4 个与洁净室蓝图 1 个。
            // 生态方块：七种地表、赤杉原木、四种树叶、三种花、垂藤、海草。
            + 17
            + (507 + 13 + 56 + 45 + 107 + 46 + 223 + 189 - 10)
            + (225 + 6 + 145)
            + (51 + 44 + 49 + 91 + 54 + 91)
            + 2
            + 1 // 3 为混合粉物品。
            + 3
            // 空电池：一至三级各一种，充电垫把它充成满电池。
            + 3
            // 储块（铜、铁、煤）3 项，斧和铲（木、铜、铁）6 项，木船 1 项。
            + 10
            + EXTRA
    );
    // 10 为与旧表重复、改登记为别名的分片物品（见 shard_alias）。13 与 6 为洁净车间分组的物品与机器壳（最后接入）。46 为物流分片放置物品：三档箱、两档罐、八档大容量罐、封闭/宽口/宽封闭管各 8 档，加筛管、限量管、抽取管、驱动件与传输节点，再加分叉管与分拣管；
    // 后期分组（#645 至 #779，18 个 -later 分组）新增：56 为其 item 条目（工业 8：misc 5、ore 1、structures 2；电力 15：1、3、3、1、2、4、1；物流 33：3、5、7、8、10）；
    // 145 为工业与电力 -later 分组的机器壳方块 147 个（工业 6+28+36+5+4=79，电力 14+8+4+5+21+8+8=68）减去已是旧表物品的 electrolyzer_t1、water_pump_t1；44 为物流 -later 分组的方块（5+4+29+2+4）占位放置物品。
    // 世界类后期分组（#747 至 #783，11 个 world-*-later 分组）另加 45 个 item 条目（秘境 13、杂项 11、区域通行 5、地貌带 5、跃迁门 4、地形生成 3、深层遗迹 2、地块 1、勘测 1，其余两组没有 item）；其 block、trigger、fluid、data 条目与世界前期分组一样不登记。
    // 生物类后期分组（14 个 bio-cls-*-later）新增：223 为其 item 条目（各分片 shard.json 里 kind 为 item 的条目逐组相加；其余 block、data 等条目不登记）。
    // 工具类后期分组（31 个 tools-*-later，后 15 个 + 前 16 个）新增：107 + 46 为其 item 条目（前 16 个分组：区域建造器 5、炮台 4、外观 1 与 2、蓝图 3、领地 2、背囊 4、灯具 5、标线 12、指南 1、敌对生物 7），49 + 91 为其 block 条目（前 16 个分组：门 21、区域建造器 4、炮台 8、外观 3 与 2、蓝图 1、栈道 22、领地 4、兑换 1、展示 17、灯具 8）（占位整格方块，放置物品同名）。
    // 生物类后期分组里的 block 条目（场地 23、机器 31，共 54）同样登记为占位整格方块，放置物品同名，接在工具类之后。
    // 生物类首期 14 个分组（bio-breeding-genome 至 bio-wild-flora）新增：189 为其 item 条目（194 减去归属玩法包的 milk、egg、fodder、seed_wheat、produce_wheat 五项，按分片 kind 为 item 逐组计数）；
    // 91 为其 block 条目（93 减去归属玩法包的 trough、pen_fence），登记为占位整格方块，放置物品同名，接在生物类后期 54 之后。2 为冷却器配套的热锭物品：热铁锭、热铜锭。最后的 1 为手摇发电机的放置物品（最后接入的分组）。
    let door_id = items.id("wooden_door").unwrap();
    assert_eq!(items.get(door_id).name, "木门");
    assert_eq!(items.get(door_id).max_stack, 16);
    let bed_id = items.id("bed").unwrap();
    assert_eq!(items.get(bed_id).name, "床");
    assert_eq!(items.get(bed_id).max_stack, 1);

    for id in original.ids() {
        let old = original.get(id);
        let expected_id = if id.0 < door_id.0 - 17 {
            id
        } else {
            // 门和床之外，沙盒目录末尾还有 3 种储块、漏斗、6 件斧铲、木船与 3 件钓鱼物品。
            ItemId(id.0 + 2 + 3 + 1 + 6 + 1 + 3)
        };
        // 生态方块 17 种插在蒸汽木叶之后，排在它后面的旧物品一起后移。
        let expected_id = if expected_id.0 > items.id("leaves_steam").unwrap().0 {
            ItemId(expected_id.0 + 17)
        } else {
            expected_id
        };
        assert_eq!(items.id(&old.key), Some(expected_id), "{}", old.key);
        let cur = items.get(expected_id);
        let is_pick = matches!(
            old.key.as_str(),
            "wooden_pick" | "copper_pick" | "iron_pick"
        );
        if is_pick {
            assert!(old.tool.is_none());
            assert!(cur.tool.is_some(), "{}", old.key);
            let mut stripped = cur.clone();
            stripped.tool = None;
            assert_eq!(&stripped, old, "物品 {id:?}");
        } else {
            assert_eq!(cur, old, "物品 {id:?}");
        }
        let makers: Vec<_> = recipes
            .makers(expected_id)
            .into_iter()
            .filter(|r| old.key != "torch" || r.id != "torch_from_charcoal")
            // 分片配方（冶炼线、与旧表重复而改作别名的物品）只是给旧物品多一些来源，旧来源一条不少。
            .filter(|r| !r.id.starts_with("shardm_") && !r.id.starts_with("shard_"))
            // 储块拆回材料只是多一个来源。
            .filter(|r| !r.id.ends_with("_from_block"))
            // 赤杉原木同样劈成木板。
            .filter(|r| r.id != "plank_from_redwood")
            // 桶改用铁锭的底座配方；木船是底座后加的配方。
            .filter(|r| !matches!(r.id.as_str(), "bucket" | "boat"))
            .map(|r| recipe_signature(&items, r))
            .collect();
        let old_makers: Vec<_> = old_recipes
            .makers(id)
            .into_iter()
            .map(|r| recipe_signature(&original, r))
            .collect();
        assert_eq!(makers, old_makers, "产出 {}", old.key);
        let uses: Vec<_> = recipes
            .uses(expected_id)
            .into_iter()
            .filter(|r| r.id != "plank_from_redwood")
            .filter(|r| {
                // 机器壳的暂定配方只是新增用途，旧物品的旧用途一项不少。
                let is_new_use = r.id.starts_with("shardm_")
                    || matches!(r.id.as_str(), "copper_block" | "iron_block" | "coal_block")
                    // 桶改用铁锭，归底座配方表。
                    || r.id == "bucket"
                    || matches!(r.id.as_str(), "hopper" | "boat")
                    || is_dig_tool(&r.id)
                    || (old.key == "plank" && matches!(r.id.as_str(), "wooden_door" | "bed"))
                    || (old.key == "fiber" && r.id == "bed")
                    || (matches!(old.key.as_str(), "charcoal" | "stick")
                        && r.id == "torch_from_charcoal");
                !is_new_use
            })
            .map(|r| recipe_signature(&items, r))
            .collect();
        let old_uses: Vec<_> = old_recipes
            .uses(id)
            .into_iter()
            .map(|r| recipe_signature(&original, r))
            .collect();
        assert_eq!(uses, old_uses, "使用 {}", old.key);
        if old.key == "plank" {
            assert!(recipes
                .uses(expected_id)
                .iter()
                .any(|r| r.id == "wooden_door"));
        }
        if matches!(old.key.as_str(), "plank" | "fiber") {
            assert!(recipes.uses(expected_id).iter().any(|r| r.id == "bed"));
        }
        if matches!(old.key.as_str(), "charcoal" | "stick") {
            assert!(recipes
                .uses(expected_id)
                .iter()
                .any(|r| r.id == "torch_from_charcoal"));
        }
    }
    let wood = items.get(items.id("wooden_pick").unwrap()).tool.unwrap();
    let copper = items.get(items.id("copper_pick").unwrap()).tool.unwrap();
    let iron = items.get(items.id("iron_pick").unwrap()).tool.unwrap();
    assert!(wood.tier < copper.tier && copper.tier < iron.tier);
    assert!(wood.speed_pct < copper.speed_pct && copper.speed_pct < iron.speed_pct);
    assert_eq!((wood.tier, copper.tier, iron.tier), (1, 2, 3));
    assert_eq!(
        (wood.speed_pct, copper.speed_pct, iron.speed_pct),
        (200, 350, 550)
    );
    assert_eq!(
        recipes.all().len(),
        // 赤杉劈木板、铁锭制桶（夹具里去掉了旧的铁板桶配方）、漏斗、木船各 1，鱼竿与烤鱼 2。
        1 + 1 + 1 + 1 + 2 + old_recipes.all().len() + 3 + 30 + 251 + (225 + 6 + 145) + 8 + 5 + 1 + 5 + 63 + 6 + 5 - 4
            // 四种组件七档各一条装配机、一条组件线配方，再加首件菌种样本 1 条
            + 4 * 7 * 2 + 1
            // 蜂巢离心 17 条里产出已登记的 14 条（乳白蜂巢出鲜奶、油润蜂巢出植物油、酒香蜂巢出乙醇，三者的产出未登记，见 comb_recipes 测试）
            + 14
            // 农业物品机器 9 条暂定配方里 8 条可接（锯木台 2、晾晒架 2、纺车 3、织机 1；晾晒架的草料出饲料，饲料归畜牧包，整条跳过）
            + 8
            // 充电垫 4 条：一档充一级电池，三档充一至三级（空电池变满电池）
            + 4
            // 手持工具的暂定配方：线缆钳 1 条
            + 1
            // 储块 6 条（铜、铁、煤各压拆一条），斧和铲 6 条。
            + 12
            // 创造电源是壳之一，但只能从创造物品栏取得，不给合成配方：少 1 条
            - 1
            // 厂房方块 12 条装配机配方；去掉旧控制器的 4 条壳配方与 4 条单方块切片配方
            + 12
            - 8
            + 11 // 原料来源配方，见 source_recipes。
    );
    // 混合机与离心机的暂定配方 6 条：三种粉料混合各一条混合、一条拆回。回收机的暂定拆解配方 63 条：21 种材料（含铁、铜）各有板、齿轮、杆三种成品件。 合金炉的暂定合金配方 5 条：青铜、黄铜、琥珀金、镍铬、焊料（钢与不锈钢配料未声明，不接）。后期分组的 145 个新机器壳放置物品各一条暂定装配机配方（见 shard_items 测试的推导）。
    // 机器壳放置物品每个一条暂定配方：233 个减去旧表已有的 8 个，加洁净车间的 6 个；手摇发电机的放置物品也有一条暂定配方，共 1 条。 另有洁净车间的切片与制芯片配方 4 档各 2 条，共 8；冶炼线暂定机器配方 5 条（洗选 2、分离 1、熔炼 2）。
    let door_recipe = recipes.get("wooden_door").expect("wooden_door recipe");
    assert_eq!(door_recipe.station, "workbench");
    let bed_recipe = recipes.get("bed").expect("bed recipe");
    assert_eq!(bed_recipe.station, "workbench");
    let ct_recipe = recipes
        .get("torch_from_charcoal")
        .expect("torch_from_charcoal recipe");
    assert_eq!(ct_recipe.station, "hand");
    let cur_without_added: Vec<_> = recipes
        .all()
        .iter()
        .filter(|r| {
            !matches!(
                r.id.as_str(),
                "wooden_door" | "torch_from_charcoal" | "bed" | "plank_from_redwood" | "hopper"
                    | "cooked_fish"
            )
                && !r.id.starts_with("shard_")
                && !r.id.starts_with("shardm_")
                // 储块的压制与拆回。
                && !r.id.ends_with("_from_block")
                && !matches!(r.id.as_str(), "bucket" | "boat" | "copper_block" | "iron_block" | "coal_block")
                && !is_dig_tool(&r.id)
        })
        .map(|r| recipe_signature(&items, r))
        .collect();
    let old_sigs: Vec<_> = old_recipes
        .all()
        .iter()
        .map(|r| recipe_signature(&original, r))
        .collect();
    assert_eq!(cur_without_added, old_sigs);
}

#[test]
fn bare_sandbox_and_extensions_do_not_cross_register() {
    let (items, recipes) = mw_sandbox::builtin().unwrap();
    assert!(items.id("workbench").is_some());
    assert!(recipes.get("plank_from_log").is_some());
    for key in [
        "wire",
        "press",
        "pipe",
        "vault_term",
        "ruin_brick",
        "bulk_core",
    ] {
        assert!(items.id(key).is_none(), "{key}");
    }
    assert!(recipes
        .all()
        .iter()
        .all(|r| matches!(r.station.as_str(), "hand" | "workbench" | "furnace")));
    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_machine::append_items(&mut catalog).unwrap();
    let (factory, _) = catalog.build().unwrap();
    assert!(factory.id("press").is_some());
    assert!(factory.id("vault_term").is_none());
    assert!(factory.id("ruin_brick").is_none());

    let mut catalog = Catalog::default();
    mw_sandbox::append_items(&mut catalog).unwrap();
    mw_content::append_region_items(&mut catalog).unwrap();
    let (regions, _) = catalog.build().unwrap();
    assert!(regions.id("ruin_brick").is_some());
    assert!(regions.id("press").is_none());
    assert!(regions.id("vault_term").is_none());
    // 装配另一个世界不能污染已存在的沙盒。32 条旧配方加铁锭制桶与赤杉劈木板，再加三种材料的斧和铲、漏斗、木船、鱼竿与烤鱼。
    assert_eq!(items.len(), 120);
    assert_eq!(recipes.all().len(), 44);
}

#[test]
fn old_saved_inventory_uses_keys_across_different_compositions() {
    use mw_items::{save, Inventory, ItemStack};
    let old = ItemRegistry::from_json(include_str!("fixtures/legacy-items.json")).unwrap();
    let (base, _) = mw_sandbox::builtin().unwrap();
    let (full, _) = default_items().unwrap();
    let mut inv = Inventory::new(2);
    inv.set(0, Some(ItemStack::new(old.id("dirt").unwrap(), 7)));
    let saved = save::to_json(&old, &inv);
    assert_ne!(base.id("dirt"), old.id("dirt"));
    for registry in [&base, &full] {
        let back = save::from_json(registry, &saved).unwrap();
        assert_eq!(back.count(registry.id("dirt").unwrap()), 7);
    }
    inv.set(1, Some(ItemStack::new(old.id("vault_term").unwrap(), 1)));
    let saved = save::to_json(&old, &inv);
    let back = save::from_json(&full, &saved).unwrap();
    assert_eq!(back.count(full.id("dirt").unwrap()), 7);
    assert_eq!(back.count(full.id("vault_term").unwrap()), 1);
    assert!(save::from_json(&base, &saved).is_err());
}
