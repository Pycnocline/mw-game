//! 冷却器机器壳的配方与热锭物品。预期值取自分片冷却器条目与手算，不从实现回填。

use mw_content::shard_blocks::register_shell_blocks;
use mw_content::shard_items::INDUSTRY_GROUPS;
use mw_content::{chem_fluid_id, default_items, load_shard, Content};
use mw_world::{BlockDef, BlockRegistry, Registry};

fn registry() -> Registry {
    let mut reg = Registry::new();
    let mut stone = BlockDef::solid("base:stone", 1);
    stone.textures = [1, 1, 2, 3, 1, 1];
    reg.register(stone).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    reg
}

fn shard_field(id: &str, field: &str) -> u64 {
    let g = INDUSTRY_GROUPS
        .iter()
        .find(|g| g.name == "industry-structures-1")
        .unwrap();
    let shard = load_shard(g.json).unwrap();
    let e = shard.entries.iter().find(|e| e.id == id).unwrap();
    e.fields[field].as_u64().unwrap()
}

#[test]
fn coolers_cool_one_hot_ingot_per_batch_for_each_hot_kind() {
    let (items, recipes) = default_items().unwrap();
    let reg = registry();
    let c = Content::load_shell(&items, &recipes, &reg).unwrap();
    // 分片：每块热锭 5000 毫秒、30 毫升冷却液，三档相同。
    let (ms, ml) = (
        shard_field("base:cooler_t2", "ms_per_ingot"),
        shard_field("base:cooler_t2", "coolant_ml_per_ingot"),
    );
    assert_eq!((ms, ml), (5000, 30));
    let coolant = chem_fluid_id("coolant").unwrap();
    let warm = chem_fluid_id("warm_water").unwrap();
    // 化工表原有 13 种流体，冷却液与暖水追加在后，编号 14、15。
    assert_eq!((coolant, warm), (14, 15));
    for tier in 2..=4u8 {
        let block = reg.lookup(&format!("base:cooler_t{tier}")).unwrap();
        let rs = c.recipes_for(block);
        assert_eq!(rs.len(), 2, "铁、铜各一种热锭");
        for (r, (hot, cooled)) in rs.iter().zip([
            ("hot_iron_ingot", "iron_ingot"),
            ("hot_copper_ingot", "copper_ingot"),
        ]) {
            assert_eq!(r.inputs, vec![(items.id(hot).unwrap().0, 1)]);
            assert_eq!(r.outputs, vec![(items.id(cooled).unwrap().0, 1)]);
            assert_eq!(r.fluids.inputs, vec![(coolant, 30)]);
            // 暖水量与冷却液量相等，没有液体凭空出现或消失。
            assert_eq!(r.fluids.outputs, vec![(warm, 30)]);
            assert_eq!(r.min_tier, tier);
            assert_eq!(r.modes.len(), 1);
            assert_eq!(r.modes[0].duration_ms, 5000);
            assert_eq!(r.modes[0].power, 8);
        }
    }
}

#[test]
fn hot_ingots_are_distinct_items_and_not_the_cooled_ones() {
    let (items, _) = default_items().unwrap();
    for (hot, cooled) in [
        ("hot_iron_ingot", "iron_ingot"),
        ("hot_copper_ingot", "copper_ingot"),
    ] {
        let (h, c) = (items.id(hot).unwrap(), items.id(cooled).unwrap());
        assert_ne!(h, c);
        assert!(h.0 > c.0, "热锭追加在旧表之后");
    }
}
