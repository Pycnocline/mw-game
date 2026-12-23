//! 每种方块在体素网格里的样子：格编码、颜色、发光、贴图和形状。

use super::lamps::lamp_look;
use super::shapes::shape_boxes;
use mw_graphics::grid::{cell, Material, ShapeBox, LAMP_ONLY, LEAFY, SHAPED, SPRIG, WATER};
use mw_graphics::voxel::textures::TileSet;
use mw_play::VoxelGame;
use mw_world::{BlockDef, BlockId, BlockRegistry, Shape};

/// 一层贴图里不透明像素的平均色。
pub fn average(tiles: &TileSet, layer: usize) -> [u8; 3] {
    let mut sum = [0u64; 3];
    let mut count = 0;
    for pixel in tiles
        .layers
        .get(layer)
        .into_iter()
        .flat_map(|l| l.chunks(4))
    {
        if pixel[3] > 127 {
            count += 1;
            for (total, &v) in sum.iter_mut().zip(pixel) {
                *total += u64::from(v);
            }
        }
    }
    sum.map(|v| (v / count.max(1)) as u8)
}

/// 一种方块在网格里怎么算：格编码里材质编号以外的标志，不进网格的为 `None`。
/// 整格不透明方块和树叶按贴图进，发光方块按灯色进，盒子拼成的按盒子进，其余当空气。
fn kind(def: &BlockDef) -> Option<u32> {
    let whole = matches!(def.shape, Shape::Full);
    let plain = def.visible && whole && !def.liquid && !def.translucent;
    if def.emission > 0 {
        Some(if plain { 0 } else { LAMP_ONLY })
    } else if plain && def.opaque {
        Some(0)
    } else if plain && def.solid {
        Some(LEAFY)
    } else if def.visible
        && !def.translucent
        && matches!(def.shape, Shape::Boxes(_) | Shape::Parts(_))
    {
        Some(SHAPED)
    } else {
        None
    }
}

/// 当空气的方块里，水面要认得出的那些标志。
fn through(def: &BlockDef) -> u32 {
    match def {
        d if d.emission > 0 => 0,
        d if d.liquid => WATER,
        d if d.visible && !d.solid && !d.translucent => SPRIG,
        _ => 0,
    }
}

/// 里面不散光的整方块。边框按镂空的贴图进网格，倒影里才有玻璃；冰看着是一整块，不进。
fn is_glass(def: &BlockDef, tiles: &TileSet, tile: u16) -> bool {
    let inside = tiles.surfaces.get(usize::from(tile)).and_then(|s| s.inside);
    let whole = def.visible && matches!(def.shape, Shape::Full) && !def.liquid;
    whole && def.translucent && inside.is_some_and(|i| i.cloudy == 0)
}

/// 每种方块在网格里的格编码，按方块编号排列。
pub struct Table {
    cells: Vec<u32>,
    /// 有没有连接臂，有的要逐格看邻居。
    arms: Vec<bool>,
}

impl Table {
    pub fn cell(&self, block: BlockId) -> u32 {
        self.cells.get(block.0 as usize).copied().unwrap_or(0)
    }

    pub fn has_arms(&self, block: BlockId) -> bool {
        self.arms.get(block.0 as usize).copied().unwrap_or(false)
    }
}

/// 格编码、材质表和形状。材质编号是方块编号加一，0 留给空气。
pub fn build(game: &VoxelGame) -> (Table, Vec<Material>, Vec<Vec<ShapeBox>>) {
    let blocks = game.tile_blocks();
    let (tiles, _) = crate::voxel_pack::tiles(&blocks, &game.tile_names());
    let registry = game.registry();
    let mut table = Table {
        cells: vec![0; registry.len()],
        arms: vec![false; registry.len()],
    };
    let mut materials = vec![Material::default(); registry.len() + 1];
    let mut shapes = Vec::new();
    let slot = |id| game.tile_slot(id);
    for (at, cell) in table.cells.iter_mut().enumerate() {
        let def = u32::try_from(at)
            .ok()
            .and_then(|i| registry.def(BlockId(i)));
        *cell = def.map_or(0, through);
    }
    for (name, faces) in &blocks {
        let Some(id) = registry.lookup(name) else {
            continue;
        };
        let Some((def, flags)) = registry.def(id).and_then(|d| {
            let glass = || is_glass(d, &tiles, faces[2]).then_some(LEAFY);
            Some((d, kind(d).or_else(glass)?))
        }) else {
            continue;
        };
        let (Ok(number), Ok(next)) = (u16::try_from(id.0 + 1), u16::try_from(shapes.len())) else {
            continue;
        };
        let at = id.0 as usize;
        let mut material = Material {
            albedo: match def.emission {
                0 => average(&tiles, usize::from(faces[2])),
                _ => def.emission_color,
            },
            emission: def.emission,
            // 倒影里的玻璃按连成一片画，逐格框出来会比真的密。
            tiles: def.finish.joins.map_or(*faces, |j| [slot(j.tiles[15]); 6]),
            ..Default::default()
        };
        if flags == LAMP_ONLY {
            material.lamp = Some(lamp_look(def, &tiles, faces[2], slot));
        }
        if flags == SHAPED {
            let boxes = shape_boxes(&def.shape, *faces, slot);
            // 模型的贴图不在方块的六个面上，颜色取最大那个盒子的。
            if let Some(first) = boxes.first() {
                material.albedo = average(&tiles, usize::from(first.tiles[2]));
            }
            table.arms[at] = boxes.iter().any(|b| b.arm.is_some());
            material.shape = Some(next);
            shapes.push(boxes);
        }
        table.cells[at] = cell(number, 0, 0) | flags;
        materials[usize::from(number)] = material;
    }
    (table, materials, shapes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn leaves_let_reflections_through_and_torches_only_give_light() {
        let stone = BlockDef::solid("a:stone", 0);
        assert_eq!(kind(&stone), Some(0));
        let leaves = BlockDef {
            opaque: false,
            ..stone.clone()
        };
        assert_eq!(kind(&leaves), Some(LEAFY));
        let torch = BlockDef {
            emission: 14,
            opaque: false,
            shape: Shape::Boxes(Vec::new().into()),
            ..stone.clone()
        };
        assert_eq!(kind(&torch), Some(LAMP_ONLY));
        let stairs = BlockDef {
            shape: Shape::Boxes(Vec::new().into()),
            ..stone.clone()
        };
        assert_eq!(kind(&stairs), Some(SHAPED));
        let glass = BlockDef {
            opaque: false,
            translucent: true,
            ..stone
        };
        assert_eq!(kind(&glass), None);
    }

    #[test]
    fn water_and_plants_are_marked_but_never_block_a_ray() {
        let water = BlockDef {
            solid: false,
            opaque: false,
            liquid: true,
            translucent: true,
            ..BlockDef::solid("a:water", 0)
        };
        let weed = BlockDef {
            solid: false,
            opaque: false,
            ..BlockDef::solid("a:weed", 0)
        };
        let glass = BlockDef {
            opaque: false,
            translucent: true,
            ..BlockDef::solid("a:glass", 0)
        };
        let lava = BlockDef {
            emission: 15,
            ..water.clone()
        };
        let marks = [&water, &weed, &glass, &lava].map(through);
        assert_eq!(marks, [WATER, SPRIG, 0, 0]);
        assert!(!marks.into_iter().any(mw_graphics::grid::occupied));
    }
}
