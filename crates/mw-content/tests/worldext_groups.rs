//! 世界扩展包接入的后期分组：方块数、顺序与中文名。期望值由各分组 shard.json 的 block 条目手数得出，不取自实现。

use mw_content::shard::load_shard;
use mw_content::shard_extra::{extra_blocks, register_extra_blocks};
use mw_content::shard_items::{item_key, WORLDEXT_GROUPS};
use mw_content::shard_names::zh_name;
use mw_world::{BlockRegistry, Registry};

/// (目录名, block 条目数)：生物地貌带 6 种植物 + 4 种树苗 + 硬土层；深层遗迹 3；勘测图 1 面板 + 5 露头；地形生成 16。
const EXPECT: [(&str, usize); 4] = [
    ("world-biome-catalog-later", 11),
    ("world-deep-ruins-later", 3),
    ("world-survey-map-later", 6),
    ("world-terrain-generation-later", 16),
];

#[test]
fn table_lists_the_world_groups_in_order() {
    let names: Vec<_> = WORLDEXT_GROUPS.iter().map(|g| g.name).collect();
    assert_eq!(names, EXPECT.map(|g| g.0));
    for (g, (_, blocks)) in WORLDEXT_GROUPS.iter().zip(EXPECT) {
        let shard = load_shard(g.json).unwrap();
        assert_eq!(
            shard.entries.iter().filter(|e| e.kind == "block").count(),
            blocks,
            "{}",
            g.name
        );
    }
}

#[test]
fn blocks_register_once_in_table_order_with_chinese_names() {
    let expected: usize = EXPECT.iter().map(|g| g.1).sum();
    assert_eq!(expected, 36);
    let list = extra_blocks(WORLDEXT_GROUPS).unwrap();
    assert_eq!(list.len(), expected);
    let mut reg = Registry::new();
    let before = reg.len();
    let ids = register_extra_blocks(&mut reg, WORLDEXT_GROUPS).unwrap();
    assert_eq!(ids.len(), expected);
    assert_eq!(reg.len(), before + expected);
    for (b, id) in list.iter().zip(&ids) {
        assert_eq!(reg.lookup(&b.id), Some(*id));
        assert_eq!(item_key(&b.id), b.key);
        assert!(zh_name(&b.key).is_some(), "{} 缺中文名", b.key);
    }
    // 再登记一次不增加任何方块。
    assert!(register_extra_blocks(&mut reg, WORLDEXT_GROUPS)
        .unwrap()
        .is_empty());
}
