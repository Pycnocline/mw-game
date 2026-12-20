//! 冶炼暂定值的自洽：炉渣与热锭守恒、数据表与平衡表一致。预期值取自暂定配方与手算，不从实现回填。

use mw_content::shard_items::{
    cooler_balance, ore_byproducts, smelter_balance as bal, SMELT_ORES, SMELT_SLAG,
};
use mw_content::{default_items, SHELL_JSON};

fn machine(block: &str) -> serde_json::Value {
    let d: serde_json::Value = serde_json::from_str(SHELL_JSON).unwrap();
    d["machines"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["block"] == block)
        .unwrap_or_else(|| panic!("{block} 没有行为映射"))
        .clone()
}

#[test]
fn one_batch_is_three_ore_for_two_hot_ingots_and_one_slag_like_the_provisional_recipe() {
    // 暂定配方 shardm_ore_smelt_*：3 份矿出 2 份锭与 1 份炉渣。
    assert_eq!(
        (bal::ORE_PER_BATCH, bal::HOT_PER_BATCH, bal::SLAG_PER_BATCH),
        (3, 2, 1)
    );
    assert_eq!(bal::ORE_PER_BATCH, bal::HOT_PER_BATCH + bal::SLAG_PER_BATCH);
    // 配方表里每条冶炼配方的第二产出正是炉渣、数量与批产量一致。
    let side: Vec<_> = ore_byproducts()
        .into_iter()
        .filter(|(id, ..)| id.starts_with("shardm_ore_smelt_"))
        .collect();
    assert_eq!(side.len(), SMELT_ORES.len());
    for (_, item, n) in side {
        assert_eq!((item.as_str(), n), (SMELT_SLAG, bal::SLAG_PER_BATCH));
    }
}

#[test]
fn the_slag_item_already_exists_with_its_chinese_name_and_adds_no_new_item() {
    let (items, _) = default_items().unwrap();
    let id = items
        .id(SMELT_SLAG)
        .expect("炉渣是分片 industry-ore 已声明的物品");
    assert_eq!(items.get(id).key, "slag");
    assert_eq!(mw_content::shard_names::zh_name("slag"), Some("炉渣"));
}

#[test]
fn port_and_cooler_machine_rows_follow_the_balance_table() {
    // 流体入口口：无配方，一只冷却液罐，罐容取平衡表；物料口不收任何物品，由炉子对映射矿单独开容量。
    let fluid = machine("base:port_fluid_in_t1");
    assert_eq!(fluid["tanks_in"], serde_json::json!([bal::FLUID_PORT_ML]));
    assert!(fluid.get("tanks_out").is_none());
    for block in ["base:port_item_in", "base:port_item_out"] {
        assert_eq!(machine(block)["input_cap"], 0, "{block}");
        assert_eq!(machine(block)["output_cap"], bal::PORT_CAP, "{block}");
    }
    // 冷却器二、三、四档工位数为 1、2、4。
    for (tier, want) in [(2u8, 1), (3, 2), (4, 4)] {
        let m = machine(&format!("base:cooler_t{tier}"));
        assert_eq!(m["slots"], cooler_balance::parallel(tier), "{tier} 档");
        assert_eq!(m["slots"], want, "{tier} 档");
    }
}
