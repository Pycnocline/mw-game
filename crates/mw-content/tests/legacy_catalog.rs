//! 迁移前的默认表来自 3653bfa 的 crates/mw-items/data。
//! 两个夹具分别按当时 builtin 的顺序连接普通表和库网表的原始行，仅压缩空白。
//! 对照端走独立的单文件读取路径，不调用多包组装或分段插入。

mod legacy_support;

use legacy_support::{
    base_recipes, is_high_tier_vault, new_base_items, placeholders_owned_by_base, recipe_signature,
};
use mw_content::default_items;
use mw_items::{ItemRegistry, RecipeRegistry};

#[test]
fn default_pack_retains_every_item_recipe_and_reverse_index() {
    // 终局与魔法分组新增物品 553，接在表尾，推导见 shard_extra 测试：item 条目 278 = 终局 98（33+21+8+13+11+12）加魔法 180（23 组逐组相加，组间无重复）；
    // block 条目的放置物品 275 = 终局 149（32+45+41+31）加魔法 126（129 个 block 减去玩法模块声明的 essence_pot 等 3 个）。
    const EXTRA: usize = (98 + 180) + (149 + 126) + 2; // 末尾 2 是工厂控制器与控制线缆
    let original = ItemRegistry::from_json(include_str!("fixtures/legacy-items.json")).unwrap();
    let old_recipes =
        RecipeRegistry::from_json(&original, include_str!("fixtures/legacy-recipes.json")).unwrap();
    let (items, recipes) = default_items().unwrap();
    assert_eq!((original.len(), old_recipes.all().len()), (355, 255));
    let new_items = new_base_items(&original);
    let mut new_recipes = base_recipes();
    new_recipes.retain(|id| old_recipes.get(id).is_none());
    assert_eq!(
        items.len(),
        original.len()
            // 冻结之后加的底座物品，从主题文件里数。
            + new_items.len()
            + 1 // 代码追加的算力单元。
            + 4 // 机械传动：传动轴、齿轮箱、传送带、机械臂（机器目录，不在底座主题里）。
            + 4 // 池式大堆芯的控制器与格架、整机汽轮机组与乏燃料水池的控制器。
            + 1 // 冷却燃料棒。
            + 15 + 11 // 芯片工序：设备与终端 15 个，中间品与成品芯片 11 种。
            + (28 - 4 - 1) - 2 // 厂房方块 28 个，减旧控制器 4 个与洁净室蓝图 1 个；五代晶片和芯片不做，再减 2。
            + (507 + 13 + 56 + 45 + 107 + 46 + 223 + 189 - 10)
            + (225 + 6 + 145)
            + (51 + 44 + 49 + 91 + 54 + 91)
            + 2
            + 1 // 3 为混合粉物品。
            + 3
            // 空电池：一至三级各一种，充电垫把它充成满电池。
            + 3
            // 库网五至七级的存储组件与盘，物品和流体各三级。
            + 12
            // 单品巨库、单液巨库控制器和储量块。
            + 3
            // 与物流分片占位方块同名的底座物品由底座先登记，分片不再追加。
            - placeholders_owned_by_base()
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

    // 旧物品的先后次序不变；中间只会插进新的底座物品和机器目录末尾的传动件。
    let order: Vec<_> = items.ids().map(|id| items.get(id).key.as_str()).collect();
    let is_old = |k: &str| original.id(k).is_some();
    let kept: Vec<_> = order.iter().copied().filter(|k| is_old(k)).collect();
    let old_order: Vec<_> = original
        .ids()
        .map(|id| original.get(id).key.as_str())
        .collect();
    assert_eq!(kept, old_order);
    let end = order.iter().rposition(|k| is_old(k)).unwrap();
    for key in &order[..end] {
        let drive = matches!(*key, "drive_shaft" | "gearbox" | "conveyor" | "robot_arm");
        assert!(
            is_old(key) || new_items.contains(*key) || drive,
            "{key} 插进了旧表"
        );
    }

    for id in original.ids() {
        let old = original.get(id);
        let expected_id = items.id(&old.key).unwrap();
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
            // 后加的底座配方只是多一个来源。
            .filter(|r| !new_recipes.contains(&r.id))
            // 分片配方（冶炼线、与旧表重复而改作别名的物品）只是给旧物品多一些来源，旧来源一条不少。
            .filter(|r| !r.id.starts_with("shardm_") && !r.id.starts_with("shard_"))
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
            // 库网五至七级组件是旧材料的新用途。
            .filter(|r| !is_high_tier_vault(&r.id))
            // 机器壳的暂定配方和后加的底座配方只是新增用途，旧物品的旧用途一项不少。
            .filter(|r| !r.id.starts_with("shardm_") && !new_recipes.contains(&r.id))
            // 机械传动的四条配方在机器目录里，同样只是新增用途。
            .filter(|r| {
                !matches!(
                    r.id.as_str(),
                    "drive_shaft" | "gearbox" | "conveyor" | "robot_arm"
                )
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
        // 减去机械传动的四条（在机器目录里，不在底座主题里）。
        recipes.all().len() - 4,
        // 后加的底座配方从主题文件里数。最前面是光伏切片与面板 2 条、电池 2 条、库网硅片 1 条、发电机 2 条（夹具里都去掉了旧的）。
        2 + 2 + 1 + 2 + old_recipes.all().len() + new_recipes.len() + 30 + 251 + (225 + 6 + 145) + 8 + 5 + 1 + 5 + 63 + 6 + 5 - 4
        // 基因实验室耗材的六条暂定徒手配方。
            + 6
            + 1 // 钨矿熔炼的暂定配方
            // 四种组件七档各一条装配机、一条组件线配方，再加首件菌种样本 1 条
            + 4 * 7 * 2 - 5 * 2 + 1 // 二至六档机壳改走流体配方
            + 1 // 钨锭打粉
            + 1 // 换算抽屉的暂定合成配方
            + 2 // 控制器、控制线缆的暂定合成配方
            // 蜂巢离心 17 条里产出已登记的 14 条（乳白蜂巢出鲜奶、油润蜂巢出植物油、酒香蜂巢出乙醇，三者的产出未登记，见 comb_recipes 测试）
            + 14
            // 农业物品机器 9 条暂定配方里 8 条可接（锯木台 2、晾晒架 2、纺车 3、织机 1；晾晒架的草料出饲料，饲料归畜牧包，整条跳过）
            + 8
            // 充电垫 4 条：一档充一级电池，三档充一至三级（空电池变满电池）
            + 4
            // 库网五至七级组件与盘各一条配方。
            + 12
            // 巨库的三个方块。
            + 3
            // 手持工具的暂定配方：线缆钳、空电池、一型与二型区域建造器各 1 条
            + 4
            // 创造电源是壳之一，但只能从创造物品栏取得，不给合成配方：少 1 条
            - 1
            // 厂房方块 28 条装配机配方；去掉旧控制器的 4 条壳配方与 4 条单方块切片配方
            + 28
            - 8
            // 芯片工序的 15 个方块，加五至七档用成品芯片装控制板的 3 条。
            + 15
            + 3
            // 池式大堆芯的控制器与格架、整机汽轮机组与乏燃料水池的控制器各一条装配机配方。
            + 4
            + 3 // 裂变燃料：铀、新燃料棒、回收铀，见 fuel_recipes。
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
            !new_recipes.contains(&r.id)
                && !matches!(
                    r.id.as_str(),
                    "drive_shaft" | "gearbox" | "conveyor" | "robot_arm"
                )
                && !r.id.starts_with("shard_")
                && !r.id.starts_with("shardm_")
                && !is_high_tier_vault(&r.id)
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
