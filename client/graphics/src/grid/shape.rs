//! 不是整格的方块在网格里的样子：台阶、半砖、栅栏、管道、机器。几个盒子各带六面贴图，
//! 连接臂另外记着朝哪个方向，那边连上了才算。

use super::{Material, MATERIALS};

/// 一种形状最多几个盒子，多的不要。和着色器里的 `SHAPE_BOXES` 一致。
pub const SHAPE_BOXES: usize = 16;

/// 形状的一个盒子，坐标单位是 1/32 格。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ShapeBox {
    /// 三个方向的下界，0 到 31。
    pub min: [u8; 3],
    /// 三个方向的上界，1 到 32，都大于下界。
    pub max: [u8; 3],
    /// 六个面的贴图，顺序同 [`Material::tiles`]。
    pub tiles: [u16; 6],
    /// 朝第几个面的方向连上时才有；`None` 一直都有。
    pub arm: Option<u8>,
}

impl ShapeBox {
    /// 第一个字：0–14 位下界，15–29 位上界减一；后三个字每个放一对面的贴图。
    /// 贴图编号不到 4096，第二个字的 12–14 位放连接方向加一。
    fn packed(self) -> [u32; 4] {
        let five = |v: [u8; 3]| (0..3).fold(0, |all, i| all | u32::from(v[i].min(31)) << (5 * i));
        let bounds = five(self.min) | five(self.max.map(|v| v.saturating_sub(1))) << 15;
        let tile = |i: usize| u32::from(self.tiles[i] & 0xfff);
        let pair = |i: usize| tile(i) | tile(i + 1) << 16;
        let arm = self.arm.map_or(0, |a| u32::from(a % 6) + 1);
        [bounds, pair(0) | arm << 12, pair(2), pair(4)]
    }
}

/// 整张材质表：前面每种材质一项，盒子接在后面，材质里记着自己的盒子从哪一项开始、有几个。
/// 放不下的形状没有盒子，当空气。
pub(super) fn table(materials: &[Material], shapes: &[Vec<ShapeBox>]) -> Vec<[u32; 4]> {
    let kept = &materials[..materials.len().min(MATERIALS)];
    let mut out: Vec<_> = kept.iter().map(|m| m.packed()).collect();
    let mut places = Vec::with_capacity(shapes.len());
    for boxes in shapes {
        let boxes = &boxes[..boxes.len().min(SHAPE_BOXES)];
        let fits = out.len() + boxes.len() <= MATERIALS;
        let count = if fits { boxes.len() } else { 0 };
        // 盒子数为 0 时起点没人看，取余只为不溢出。
        places.push((out.len() % MATERIALS) as u32 | (count as u32) << 16);
        out.extend(boxes[..count].iter().map(|b| b.packed()));
    }
    for (slot, material) in out.iter_mut().zip(kept) {
        if let Some(shape) = material.shape {
            slot[1] = places.get(usize::from(shape)).copied().unwrap_or(0);
            slot[2] = 0;
            slot[3] = 0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLAB: ShapeBox = ShapeBox {
        min: [0; 3],
        max: [32, 16, 32],
        tiles: [1, 2, 3, 4, 5, 6],
        arm: None,
    };

    #[test]
    fn boxes_follow_the_materials_and_are_found_from_them() {
        let shaped = Material {
            shape: Some(1),
            ..Default::default()
        };
        let arm = ShapeBox {
            arm: Some(5),
            ..SLAB
        };
        let table = table(
            &[Material::default(), shaped],
            &[vec![SLAB], vec![SLAB, arm]],
        );
        assert_eq!(table.len(), 2 + 3);
        assert_eq!(table[1][1], 3 | 2 << 16);
        assert_eq!(table[3][0], 31 << 15 | 15 << 20 | 31 << 25);
        assert_eq!(table[3][1], 1 | 2 << 16);
        assert_eq!(table[4][1], 1 | 6 << 12 | 2 << 16);
    }

    #[test]
    fn a_shape_that_does_not_fit_has_no_boxes() {
        let mut materials = vec![Material::default(); MATERIALS];
        materials[7].shape = Some(0);
        let table = table(&materials, &[vec![SLAB]]);
        assert_eq!(table.len(), MATERIALS);
        assert_eq!(table[7][1] >> 16, 0);
    }
}
