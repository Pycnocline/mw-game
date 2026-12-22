//! 发光格的清单：随区块增删，按到某点的远近取最近几盏。给灯影和灯光采样用。
//!
//! 同一个 4×4×4 小块里的发光格合成一盏，岩浆湖之类不会把清单撑爆。
use crate::grid::{Material, CELLS};
use std::collections::HashMap;

/// 一盏灯。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Light {
    /// 世界坐标。
    pub position: [f32; 3],
    /// 颜色（显示编码）。
    pub color: [u8; 3],
    /// 照得到的距离（方块），取发光强度。
    pub radius: f32,
}

/// 按区块记着的灯。
#[derive(Default)]
pub struct LightList {
    chunks: HashMap<[i32; 3], Vec<Light>>,
}

impl LightList {
    /// 记下一个区块的发光格，替换原来的。`materials` 按材质编号排列。
    pub fn set(&mut self, chunk: [i32; 3], cells: &[u32; CELLS], materials: &[Material]) {
        // 小块下标到（坐标和、格数、最强的材质）。
        let mut blocks = [([0u32; 3], 0u32, Material::default()); 64];
        for (i, &c) in cells.iter().enumerate() {
            let Some(&m) = materials.get((c & 0xffff) as usize) else {
                continue;
            };
            if m.emission == 0 {
                continue;
            }
            let at = [i % 16, i / 256, i / 16 % 16];
            let block = &mut blocks[at[0] / 4 + at[2] / 4 * 4 + at[1] / 4 * 16];
            for (sum, v) in block.0.iter_mut().zip(at) {
                *sum += v as u32;
            }
            block.1 += 1;
            if m.emission > block.2.emission {
                block.2 = m;
            }
        }
        let found: Vec<_> = blocks
            .iter()
            .filter(|b| b.1 > 0)
            .map(|&(sum, count, m)| Light {
                position: [0, 1, 2]
                    .map(|a| (chunk[a] * 16) as f32 + sum[a] as f32 / count as f32 + 0.5),
                color: m.albedo,
                radius: f32::from(m.emission.min(15)),
            })
            .collect();
        if found.is_empty() {
            self.chunks.remove(&chunk);
        } else {
            self.chunks.insert(chunk, found);
        }
    }

    /// 区块卸载。
    pub fn remove(&mut self, chunk: [i32; 3]) {
        self.chunks.remove(&chunk);
    }

    /// 离 `eye` 最近的至多 `count` 盏，由近到远。
    pub fn nearest(&self, eye: [f32; 3], count: usize) -> Vec<Light> {
        let squared = |l: &Light| {
            (0..3)
                .map(|a| (l.position[a] - eye[a]).powi(2))
                .sum::<f32>()
        };
        let mut all: Vec<_> = self.chunks.values().flatten().copied().collect();
        all.sort_by(|a, b| squared(a).total_cmp(&squared(b)));
        all.truncate(count);
        all
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grid::cell;

    fn lamp() -> Vec<Material> {
        let dark = Material::default();
        let lit = Material {
            albedo: [255, 200, 100],
            emission: 14,
            ..Default::default()
        };
        vec![dark, lit]
    }

    #[test]
    fn neighbours_merge_and_the_closest_comes_first() {
        let mut cells = Box::new([0; CELLS]);
        cells[0] = cell(1, 0, 0);
        cells[1] = cell(1, 0, 0);
        cells[15] = cell(1, 0, 0);
        let mut list = LightList::default();
        list.set([1, 0, 0], &cells, &lamp());
        let near = list.nearest([32., 0., 0.], 8);
        assert_eq!(near.len(), 2);
        assert_eq!(near[0].position, [31.5, 0.5, 0.5]);
        assert_eq!(near[1].position, [17., 0.5, 0.5]);
        assert_eq!(near[0].radius, 14.);
        assert_eq!(list.nearest([0.; 3], 1).len(), 1);
    }

    #[test]
    fn a_chunk_without_lamps_leaves_no_entry() {
        let mut cells = Box::new([0; CELLS]);
        cells[7] = cell(1, 0, 0);
        let mut list = LightList::default();
        list.set([0; 3], &cells, &lamp());
        list.set([0; 3], &Box::new([0; CELLS]), &lamp());
        assert!(list.nearest([0.; 3], 4).is_empty());
    }
}
