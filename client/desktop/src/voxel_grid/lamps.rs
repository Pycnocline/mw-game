//! 灯笼、火把这类不是整格的灯在体素网格里的样子。

use super::table::average;
use mw_graphics::grid::{LampLook, LampPart};
use mw_graphics::voxel::textures::TileSet;
use mw_world::{Aabb, BlockDef, Shape};

/// 不是整格的灯在倒影里的样子：先留发光的盒子，再留大的。花草一类的面片没有盒子，倒影里看不见。
/// `tile` 是没有自己贴图的盒子用的那一层，`slot` 把模型贴图换成层号。
pub fn lamp_look(
    def: &BlockDef,
    tiles: &TileSet,
    tile: u16,
    slot: impl Fn(u32) -> u16,
) -> LampLook {
    let mut boxes: Vec<(Aabb, bool, u16)> = match &def.shape {
        Shape::Boxes(boxes) => boxes.iter().map(|&b| (b, true, tile)).collect(),
        Shape::Parts(model) => {
            // 一个都没标灯芯，就是整个都亮。
            let all = !model.boxes().iter().any(|b| b.glow);
            let boxes = model.boxes().iter();
            boxes
                .map(|b| (b.tilt.bounds(&b.aabb), b.glow || all, slot(b.textures[0])))
                .collect()
        }
        Shape::Full | Shape::Cross(_) => Vec::new(),
    };
    let size = |b: &Aabb| -> u32 {
        let sides = b.min.iter().zip(b.max);
        sides
            .map(|(&a, z)| u32::from(z.saturating_sub(a)))
            .product()
    };
    boxes.sort_by_key(|(b, glow, _)| std::cmp::Reverse((*glow, size(b))));
    let core = boxes.first().map_or(tile, |b| b.2);
    LampLook {
        parts: std::array::from_fn(|i| {
            let &(Aabb { min, max }, glow, _) = boxes.get(i)?;
            Some(LampPart { min, max, glow })
        }),
        color: average(tiles, usize::from(core)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{PartBox, PartsShape, Tilt};

    #[test]
    fn a_lantern_shows_its_core_before_its_frame() {
        let part = |min, max, glow| PartBox {
            aabb: Aabb { min, max },
            textures: [u32::from(glow); 6],
            tilt: Tilt::NONE,
            glow,
            flame: false,
        };
        let frame = part([0; 3], [32, 4, 32], false);
        let post = part([15, 4, 15], [17, 8, 17], false);
        let core = part([8, 8, 8], [24, 24, 24], true);
        let shape = PartsShape::new(vec![frame, post, core], None).expect("形状");
        let lantern = BlockDef {
            shape: Shape::Parts(shape.into()),
            ..BlockDef::solid("a:lantern", 0)
        };
        let tiles = TileSet::placeholder(8);
        let look = lamp_look(&lantern, &tiles, 0, |id| 5 + id as u16);
        let [first, second] = look.parts.map(|p| p.expect("两个盒子都要有"));
        assert!(first.glow && first.min == [8; 3]);
        assert!(!second.glow && second.max == [32, 4, 32]);
        assert_eq!(look.color, average(&tiles, 6));
    }
}
