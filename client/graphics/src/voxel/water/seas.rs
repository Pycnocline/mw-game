//! 水面有多像大海：浪有多大，水有多清。大海清，河湖浑。
//!
//! 水有多清只看地点：四周一百来格里露天的水面占几成。大海中间全是水，河湖两边都是岸，
//! 岸边到外海慢慢变清。不看视距，也不记从前见过什么，同一处水任何时候看都一样。
use bytemuck::{Pod, Zeroable};
use std::collections::HashMap;

/// 往四面各看这么多个区块。
const AROUND: usize = 3;
/// 水面占到这么多开始像海，到后一个数完全是海。六十格宽的河约占一半，还算河。
const SHARE: [f32; 2] = [0.55, 0.75];
/// 给着色器的一张方图，每格一个区块列，相机在正中。与 `water_planar.wgsl` 的 `SEA_MAP` 相同。
const EDGE: usize = 64;
/// 最小的水塘波纹有多大，着色器里没列出高度的水也用它（`water_planar.wgsl` 里有同一个数）。
pub(super) const STILL: f32 = 0.3;

/// 总面积 `area` 格的水面，波纹是大海的几分之几：风吹过的水面越长，浪越大。
pub(super) fn liveliness(area: f32) -> f32 {
    let t = ((area.max(1.) / 1500.).log2() / (60000f32 / 1500.).log2()).clamp(0., 1.);
    STILL + (1. - STILL) * t * t * (3. - 2. * t)
}

/// 一列区块：加载了几个，露天的水面有多少格。
#[derive(Clone, Copy, Default)]
struct Column {
    chunks: u32,
    open: f32,
}

/// 已加载的各列区块里有多少露天的水。
#[derive(Default)]
pub(super) struct Open {
    columns: HashMap<[i32; 2], Column>,
    /// 每改一次加一，图据此知道要不要重算。
    changes: u64,
}

impl Open {
    /// 加载了区块 `key`，里面有 `open` 格露天的水。
    pub fn add(&mut self, key: [i32; 3], open: f32) {
        let column = self.columns.entry([key[0], key[2]]).or_default();
        column.chunks += 1;
        column.open += open;
        self.changes += 1;
    }

    /// 换渲染原点：列坐标减去 `by`。
    pub fn shift(&mut self, [x, z]: [i32; 2]) {
        self.columns = std::mem::take(&mut self.columns)
            .into_iter()
            .map(|([a, b], c)| ([a - x, b - z], c))
            .collect();
        self.changes += 1;
    }

    /// 卸下区块 `key`，数目要与加载时相同。
    pub fn remove(&mut self, key: [i32; 3], open: f32) {
        let place = [key[0], key[2]];
        if let Some(column) = self.columns.get_mut(&place) {
            column.chunks -= 1;
            column.open -= open;
            if column.chunks == 0 {
                self.columns.remove(&place);
            }
            self.changes += 1;
        }
    }
}

/// 布局与着色器里的 `Seas` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct SeaMap {
    /// 图的左上角是哪一列区块，后两项空着。
    corner: [f32; 4],
    /// 每列有几成像海，0 到 255，先横后竖。
    cells: [[u8; EDGE]; EDGE],
}

/// 相机周围的图，区块或相机所在的列变了才重算。
pub(super) struct Seas {
    pub map: Box<SeaMap>,
    made: Option<([i32; 2], u64)>,
}

impl Seas {
    pub fn new() -> Self {
        Self {
            map: Box::new(SeaMap::zeroed()),
            made: None,
        }
    }

    pub fn follow(&mut self, open: &Open, eye: [f32; 2]) {
        let half = EDGE as i32 / 2;
        let corner = eye.map(|v| (v / 16.).floor() as i32 - half);
        if self.made == Some((corner, open.changes)) {
            return;
        }
        self.made = Some((corner, open.changes));
        self.map.corner = [corner[0] as f32, corner[1] as f32, 0., 0.];
        // 横竖各加一遍：每格是四周加载了几列、水有多少。
        const WIDE: usize = EDGE + 2 * AROUND;
        let mut rows = vec![[[0f32; 2]; EDGE]; WIDE];
        for (z, row) in rows.iter_mut().enumerate() {
            let at = |x: usize| {
                let place = [(corner[0], x), (corner[1], z)].map(|(c, v)| c + v as i32);
                let column = open.columns.get(&place.map(|v| v - AROUND as i32));
                column.map_or([0.; 2], |c| [1., c.open.clamp(0., 256.) / 256.])
            };
            let line: [[f32; 2]; WIDE] = std::array::from_fn(at);
            *row = std::array::from_fn(|x| sum(&line[x..=x + 2 * AROUND]));
        }
        for (z, cells) in self.map.cells.iter_mut().enumerate() {
            for (x, cell) in cells.iter_mut().enumerate() {
                let near: [[f32; 2]; 2 * AROUND + 1] = std::array::from_fn(|k| rows[z + k][x]);
                *cell = (seaward(sum(&near)) * 255.).round() as u8;
            }
        }
    }
}

fn sum(parts: &[[f32; 2]]) -> [f32; 2] {
    parts
        .iter()
        .fold([0.; 2], |s, p| [s[0] + p[0], s[1] + p[1]])
}

/// 四周一共 `columns` 列，水盖住其中 `wet` 列，有几成像海。什么都没加载的地方当清水。
fn seaward([columns, wet]: [f32; 2]) -> f32 {
    if columns < 0.5 {
        return 1.;
    }
    let t = ((wet / columns - SHARE[0]) / (SHARE[1] - SHARE[0])).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shader_agrees_on_the_numbers() {
        let source = include_str!("../shaders/top/water_planar.wgsl");
        assert!(source.contains(&format!("const STILL = {STILL};")));
        assert!(source.contains(&format!("const SEA_MAP = {EDGE};")));
    }

    /// 视距 `view`、相机在 `eye` 列时，把世界加载好；`wet` 给出一格是不是水。
    fn loaded(view: i32, eye: [i32; 2], wet: impl Fn(i32, i32) -> bool) -> Open {
        let mut open = Open::default();
        for x in -view..=view {
            for z in -view..=view {
                let (cx, cz) = (eye[0] + x, eye[1] + z);
                let cells = (0..256).map(|k| (cx * 16 + k % 16, cz * 16 + k / 16));
                let water = cells.filter(|&(x, z)| wet(x, z)).count() as f32;
                open.add([cx, 3, cz], water);
                open.add([cx, 4, cz], 0.);
            }
        }
        open
    }

    /// 第 `at` 列有几成像海。
    fn sea(open: &Open, eye: [i32; 2], at: [i32; 2]) -> f32 {
        let mut seas = Seas::new();
        seas.follow(open, eye.map(|v| v as f32 * 16. + 8.));
        let [x, z] = [0, 1].map(|k| (at[k] - seas.map.corner[k] as i32) as usize);
        f32::from(seas.map.cells[z][x]) / 255.
    }

    #[test]
    fn a_sea_is_a_sea_and_a_river_a_river_at_every_view_distance() {
        for view in [2, 4, 8, 12] {
            let ocean = loaded(view, [0, 0], |_, _| true);
            assert_eq!(sea(&ocean, [0, 0], [0, 0]), 1., "视距 {view} 的大海");
            let river = loaded(view, [0, 0], |x, _| (-12..12).contains(&x));
            assert_eq!(sea(&river, [0, 0], [0, 0]), 0., "视距 {view} 的河");
        }
        let lake = loaded(8, [0, 0], |x, z| x.abs() < 30 && z.abs() < 25);
        assert_eq!(sea(&lake, [0, 0], [0, 0]), 0., "湖");
        let wide = loaded(8, [0, 0], |x, _| (-22..38).contains(&x));
        assert_eq!(sea(&wide, [0, 0], [0, 0]), 0., "六十格宽的河");
    }

    #[test]
    fn a_place_looks_the_same_wherever_one_comes_from() {
        // x 大于 0 是海，左边有一条二十格宽的河流进来。
        let coast = |x: i32, z: i32| x > 0 || (0..20).contains(&z);
        let at = |eye| {
            let open = loaded(8, eye, coast);
            [[-6, 0], [2, 0], [4, 0]].map(|p| sea(&open, eye, p))
        };
        let [river, shore, deep] = at([0, 0]);
        assert_eq!((river, deep), (0., 1.));
        assert!(shore > 0.1, "岸边慢慢变清：{shore}");
        assert_eq!(at([0, 0]), at([1, 2]));
    }

    #[test]
    fn unloading_undoes_loading() {
        let mut open = loaded(4, [0, 0], |_, _| true);
        for x in -4..=4 {
            for z in -4..=4 {
                open.remove([x, 3, z], 256.);
                open.remove([x, 4, z], 0.);
            }
        }
        assert!(open.columns.is_empty());
        open.remove([0, 3, 0], 256.);
        assert_eq!(sea(&open, [0, 0], [0, 0]), 1., "没加载的地方当清水");
    }
}
