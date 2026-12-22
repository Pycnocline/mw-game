//! 台阶、半砖、栅栏、管道、机器这类盒子拼成的方块在体素网格里的样子。

use mw_graphics::grid::{ShapeBox, SHAPE_BOXES};
use mw_world::{PartBox, Shape};

/// 每个方向的连接臂最多留几个盒子。六个方向都连上时主体还有四个。
const ARM_BOXES: usize = 2;

/// 形状的盒子，大的在前。放不下时先丢小的。`faces` 是没有自己贴图的盒子用的六面，
/// `slot` 把模型贴图换成层号。火苗不算。
pub fn shape_boxes(shape: &Shape, faces: [u16; 6], slot: impl Fn(u32) -> u16) -> Vec<ShapeBox> {
    let of = |b: &PartBox, arm| {
        let bounds = b.tilt.bounds(&b.aabb);
        ShapeBox {
            min: bounds.min,
            max: bounds.max,
            tiles: b.textures.map(&slot),
            arm,
        }
    };
    match shape {
        Shape::Boxes(boxes) => {
            let plain = |b: &mw_world::Aabb| ShapeBox {
                min: b.min,
                max: b.max,
                tiles: faces,
                arm: None,
            };
            largest(boxes.iter().map(plain).collect(), SHAPE_BOXES)
        }
        Shape::Parts(model) => {
            let solid = |list: &[PartBox], arm| -> Vec<ShapeBox> {
                let list = list.iter().filter(|b| !b.flame);
                list.map(|b| of(b, arm)).collect()
            };
            let arms: Vec<_> = (model.arms().iter())
                .flat_map(|a| (0u8..).zip(&a.boxes))
                .flat_map(|(i, list)| largest(solid(list, Some(i)), ARM_BOXES))
                .collect();
            let mut all = largest(solid(model.boxes(), None), SHAPE_BOXES - arms.len());
            all.extend(arms);
            all
        }
        Shape::Full | Shape::Cross(_) => Vec::new(),
    }
}

fn largest(mut boxes: Vec<ShapeBox>, most: usize) -> Vec<ShapeBox> {
    let size = |b: &ShapeBox| -> u32 {
        let sides = b.min.iter().zip(b.max);
        sides
            .map(|(&a, z)| u32::from(z.saturating_sub(a)))
            .product()
    };
    boxes.sort_by_key(|b| std::cmp::Reverse(size(b)));
    boxes.truncate(most);
    boxes
}

#[cfg(test)]
mod tests {
    use super::*;
    use mw_world::{Aabb, Arms, PartsShape, Tilt};

    fn part(min: [u8; 3], max: [u8; 3], texture: u32) -> PartBox {
        PartBox {
            aabb: Aabb { min, max },
            textures: [texture; 6],
            tilt: Tilt::NONE,
            glow: false,
            flame: false,
        }
    }

    #[test]
    fn stairs_keep_both_boxes_and_the_block_faces() {
        let step = Aabb {
            min: [0, 16, 16],
            max: [32; 3],
        };
        let base = Aabb {
            min: [0; 3],
            max: [32, 16, 32],
        };
        let boxes = shape_boxes(&Shape::Boxes(vec![step, base].into()), [7; 6], |_| 0);
        assert_eq!(boxes.len(), 2);
        assert_eq!((boxes[0].max, boxes[0].tiles), ([32, 16, 32], [7; 6]));
    }

    #[test]
    fn a_busy_model_keeps_its_largest_boxes_and_every_arm() {
        let small = |i: u8| part([i; 3], [i + 1; 3], 1);
        let mut core: Vec<_> = (0..20).map(small).collect();
        core.push(part([4; 3], [28; 3], 2));
        let arm = vec![part([28, 12, 12], [32, 20, 20], 3); 3];
        let arms = Arms {
            group: 1,
            boxes: std::array::from_fn(|_| arm.clone()),
        };
        let shape = PartsShape::new(core, Some(arms)).expect("形状");
        let boxes = shape_boxes(&Shape::Parts(shape.into()), [0; 6], |id| id as u16);
        assert_eq!(boxes.len(), SHAPE_BOXES);
        assert_eq!(boxes[0].tiles, [2; 6]);
        let count = |i| boxes.iter().filter(|b| b.arm == Some(i)).count();
        assert!((0..6).all(|i| count(i) == ARM_BOXES));
    }
}
