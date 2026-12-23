//! 只取仓库默认包里用到的方块和贴图。槽位由材质和网格共用，缺贴图就停止导出。
use mw_graphics::voxel::{pack_load, textures::TileSet};
use mw_world::{Aabb, BlockDef, Cover, FluidSpec, Registry, Shape};
use std::path::Path;

/// 生物身体的贴图槽。
pub(super) const BODY: u16 = 1;
/// 生物眼睛的贴图槽。
pub(super) const EYES: u16 = 2;
const COVER: u16 = 3;
const LEAVES: u16 = 4;

/// 六面的顺序和区块顶点一致，正面朝 +Z。
const BLOCKS: &[(&str, [u16; 6])] = &[
    ("base:grass", [5, 5, 6, 7, 5, 5]),
    ("base:stone", [8; 6]),
    ("base:log", [9, 9, 10, 10, 9, 9]),
    ("base:leaves", [11; 6]),
    ("base:flower_red", [12; 6]),
    ("base:brick", [13; 6]),
    ("base:planks", [14; 6]),
    ("base:glass", [15; 6]),
    ("base:industrial_lamp", [16; 6]),
    ("base:bulk_furnace_t1", [17, 17, 18, 18, 17, 17]),
    ("base:air_separator_t2", [19, 19, 20, 20, 19, 19]),
    ("base:water", [21; 6]),
];

/// 只从源码树加载材质，忽略玩家设置和外部资源包。
pub fn tiles() -> Result<TileSet, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../assets/packs/default");
    let stack = pack_load::PackStack::new(vec![pack_load::load_dir(&dir)?]);
    let blocks: Vec<_> = BLOCKS
        .iter()
        .map(|&(name, ids)| (name.to_owned(), ids))
        .collect();
    let named = [
        (BODY, "clay".into()),
        (EYES, "vault_crystal_block".into()),
        (COVER, "cover:base:grass".into()),
        (LEAVES, "bushy:base:leaves".into()),
    ];
    let (set, errors) = stack.build_tiles_named(&blocks, &named, (0.6, 0.5));
    if !errors.is_empty() {
        return Err(errors.join("\n"));
    }
    Ok(set)
}

/// 只登记绘制、打光需要的属性，不加载存档或玩法。
pub(super) fn registry() -> Result<Registry, String> {
    let mut reg = Registry::new();
    for &(name, slots) in BLOCKS {
        let mut b = BlockDef::solid(name, slots[0].into());
        b.textures = slots.map(u32::from);
        match name {
            "base:grass" => {
                b.finish.joins_slope = true;
                b.finish.cover = Some(Cover {
                    texture: COVER.into(),
                    amount: 217,
                    high: None,
                });
            }
            "base:leaves" => {
                b.opaque = false;
                b.waving = true;
                b.finish.bushy = Some(LEAVES.into());
            }
            "base:flower_red" => {
                b.opaque = false;
                b.solid = false;
                b.waving = true;
                b.shape = Shape::Cross(Aabb::FULL);
            }
            "base:glass" => b.opaque = false,
            "base:industrial_lamp" => {
                b.emission = 14;
                b.emission_color = [255, 198, 130];
            }
            "base:water" => {
                reg.register_fluid(FluidSpec {
                    name: name.into(),
                    texture: slots[0].into(),
                    class: mw_world::FluidClass::Water,
                    max_flow: 7,
                    tick_interval: 1,
                    infinite: true,
                    translucent: true,
                    emission: 0,
                    light_filter: 1,
                })?;
                continue;
            }
            _ => {}
        }
        reg.register(b)?;
    }
    Ok(reg)
}
