//! 冶炼线与合金炉的机器壳按工位共用配方表。预期数量由配方表独立数出，不从实现回填。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::{default_items, Content};
use mw_world::{BlockRegistry, Registry};

fn registry(with_shells: bool) -> Registry {
    let mut reg = Registry::new();
    let mut stone = mw_world::BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    if with_shells {
        register_shell_blocks(&mut reg).unwrap();
    }
    reg
}

#[test]
fn smelting_line_machines_share_one_recipe_list_per_station() {
    let (items, recipes) = default_items().unwrap();
    let full = registry(true);
    let c = Content::load_shell(&items, &recipes, &full).unwrap();
    let id = |n: &str| full.lookup(&format!("base:{n}")).unwrap();
    let key = |item: u32| items.get(mw_items::ItemId(item)).key.clone();
    // 每个工位的配方条数由 ore_recipes 的表独立数出：洗选 2、分离 1、熔炼 2；二、三档熔炉另有炉渣出铅锭、钨矿出钨锭各 1 条；分离另有炉渣提铬、铅锭脱银各 1 条。
    for (blocks, want) in [
        (vec!["washer_t1", "washer_t2", "washer_t3", "washer_t4"], 2),
        (
            vec![
                "separator_t3",
                "separator_t4",
                "separator_t5",
                "separator_t6",
            ],
            3,
        ),
        (vec!["furnace_t2", "furnace_t3"], 4),
    ] {
        for b in blocks {
            assert_eq!(c.recipes_for(id(b)).len(), want, "{b}");
        }
    }
    // 洗选：3 份粉分出 2 份粉与 1 份尾砂，3000 毫秒，一档功率 1：每 50 毫秒一份，共 60 单位。
    let wash = c
        .recipes_for(id("washer_t1"))
        .iter()
        .find(|r| r.inputs.len() == 1 && key(r.inputs[0].0) == "iron_dust")
        .unwrap();
    let outs: Vec<_> = wash.outputs.iter().map(|&(i, n)| (key(i), n)).collect();
    assert_eq!(
        outs,
        [("iron_dust".to_owned(), 2), ("tailings".to_owned(), 1)]
    );
    assert_eq!(wash.inputs[0].1, 3);
    assert_eq!(wash.modes[0].duration_ms, 3000);
    assert_eq!(wash.modes[0].power, 60 * 1000 / 3000);
    // 熔炼：3 份矿出 2 份锭与 1 份炉渣，4000 毫秒，功率 1：共 80 单位。
    let smelt = c
        .recipes_for(id("furnace_t3"))
        .iter()
        .find(|r| key(r.inputs[0].0) == "copper_ore")
        .unwrap();
    let outs: Vec<_> = smelt.outputs.iter().map(|&(i, n)| (key(i), n)).collect();
    assert_eq!(
        outs,
        [("copper_ingot".to_owned(), 2), ("slag".to_owned(), 1)]
    );
    assert_eq!(smelt.modes[0].power, 80 * 1000 / 4000);
    // 分离：4 份尾砂补收 1 份粉，5000 毫秒，功率 2：共 200 单位。
    let sep = c
        .recipes_for(id("separator_t6"))
        .iter()
        .find(|r| key(r.inputs[0].0) == "tailings")
        .unwrap();
    assert_eq!(
        (key(sep.inputs[0].0), sep.inputs[0].1, sep.outputs.len()),
        ("tailings".to_owned(), 4, 1)
    );
    assert_eq!(sep.modes[0].power, 200 * 1000 / 5000);
}

#[test]
fn alloyers_share_one_alloy_list_and_conserve_mass() {
    let (items, recipes) = default_items().unwrap();
    let full = registry(true);
    let c = Content::load_shell(&items, &recipes, &full).unwrap();
    let id = |n: &str| full.lookup(&format!("base:{n}")).unwrap();
    let key = |item: u32| items.get(mw_items::ItemId(item)).key.clone();
    // 合金配方 6 条：青铜、黄铜、琥珀金、镍铬、不锈钢、焊料；一至五档共用。
    for t in 1..=5 {
        assert_eq!(c.recipes_for(id(&format!("alloyer_t{t}"))).len(), 6, "t{t}");
    }
    // 质量守恒：投入锭数等于产出锭数，不损耗。
    for r in c.recipes_for(id("alloyer_t3")) {
        let put: u32 = r.inputs.iter().map(|x| x.1).sum();
        assert_eq!(r.outputs.len(), 1);
        assert_eq!(put, r.outputs[0].1, "{}", key(r.outputs[0].0));
    }
    // 青铜：3 铜锭 + 1 锡锭得 4 青铜锭，4000 毫秒，功率 1：共 80 单位。
    let bronze = c
        .recipes_for(id("alloyer_t1"))
        .iter()
        .find(|r| key(r.outputs[0].0) == "ingot_bronze")
        .unwrap();
    assert_eq!(bronze.modes[0].duration_ms, 4000);
    assert_eq!(bronze.modes[0].power, 80 * 1000 / 4000);
}
