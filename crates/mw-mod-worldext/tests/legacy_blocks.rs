//! 3653bfa 中先登记地形，再按旧入口登记两组内容的全部 142 个方块；之后在箱子后面加了 3 种储块，其后编号与纹理槽顺移 3。
//! 新增生态方块后编号再顺移 17、纹理槽顺移 45（正式版前不保存档兼容）；碎石方块再插一位，各顺移 1。
//! 遗迹宝箱登记在地形段，其后编号与纹理槽再顺移 1。
//! 最后 12 行是后来追加在库网表尾的染色线缆；它们前面 3 行是单品、单液巨库控制器（可交互）和储量块，
//! 接在库网表尾，染色线缆因此编号顺移 3、纹理槽顺移 7（两个带朝向方块各 3 张，储量块 1 张）。
//! 各列为原始编号、名称、六面纹理、碰撞/遮挡/交互/支撑、破坏用时、发光等级与颜色。

use mw_world::{BlockId, BlockRegistry, Registry};
use mw_worldgen::Palette;

#[test]
fn every_non_terrain_definition_keeps_its_slot_and_properties() {
    let mut registry = Registry::new();
    Palette::register(&mut registry).unwrap();
    let first = registry.len();
    let mut ids = mw_machine::register_machine_blocks(&mut registry).unwrap();
    ids.extend(mw_vault::register_vault_blocks(&mut registry).unwrap());
    let expected = include_str!("fixtures/legacy-blocks.txt");
    assert_eq!(ids.len(), expected.lines().count());
    assert_eq!(registry.len(), first + ids.len());
    for (index, (id, row)) in ids.into_iter().zip(expected.lines()).enumerate() {
        assert_eq!(id, BlockId((first + index) as u32));
        let d = registry.def(id).unwrap();
        assert_eq!(registry.lookup(&d.name), Some(id));
        assert_eq!(
            format!(
                "{} {} {:?} {}{}{}{} {} {} {:?}",
                id.0,
                d.name,
                d.textures,
                u8::from(d.solid),
                u8::from(d.opaque),
                u8::from(d.usable),
                u8::from(d.needs_support),
                d.break_ms,
                d.emission,
                d.emission_color
            ),
            row
        );
    }
}
