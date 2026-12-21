//! 矿床（ore.md 第 1、2 节）：按种子散点、带最小间距，不用固定网格。
//! 每个矿床有矿体（可采）、矿根（中心一块）和地表露头。

use crate::hash::{below, hash2, hash3};
use crate::palette::{BlockId, Palette};
use crate::terrain::{HeightSource, SEA_LEVEL};

const CELL: i64 = 96;
const MARGIN: i64 = 16;
pub const MAX_RADIUS: i64 = 14;

#[derive(Clone, Debug)]
pub struct DepositKind {
    pub weight: u32,
    pub y_min: i64,
    pub y_max: i64,
    pub radius: i64,
    pub main: (BlockId, u32),
    pub companions: Vec<(BlockId, u32)>,
    pub trace: Option<(BlockId, u32)>,
    pub root: BlockId,
}

impl DepositKind {
    fn pick(&self, h: u64) -> BlockId {
        let parts = std::iter::once(self.main)
            .chain(self.companions.iter().copied())
            .chain(self.trace);
        let total: u64 = parts.clone().map(|p| u64::from(p.1)).sum();
        let mut roll = below(h, total);
        for (b, w) in parts {
            if roll < u64::from(w) {
                return b;
            }
            roll -= u64::from(w);
        }
        self.main.0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deposit {
    pub x: i64,
    pub y: i64,
    pub z: i64,
    pub kind: usize,
}

pub trait DepositSource: Send + Sync {
    fn kinds(&self) -> &[DepositKind];
    /// 锚点落在矩形 [x0, x1] × [z0, z1] 内（含边界）的矿床，按格点顺序排列。
    fn anchors_in(
        &self,
        seed: i64,
        height: &dyn HeightSource,
        x0: i64,
        z0: i64,
        x1: i64,
        z1: i64,
    ) -> Vec<Deposit>;
}

#[derive(Clone, Debug)]
pub struct ScatteredDeposits {
    pub kinds: Vec<DepositKind>,
    pub presence_percent: u64,
}

impl ScatteredDeposits {
    /// 本土的默认矿床表：浅层铁铜、中层煤锡、深层混合矿。
    pub fn native_default(p: &Palette) -> Self {
        let o = |i: usize| p.ore[i];
        let kind = |weight,
                    y_min,
                    y_max,
                    radius,
                    main: usize,
                    comp: &[usize],
                    trace: usize,
                    root: usize| DepositKind {
            weight,
            y_min,
            y_max,
            radius,
            main: (o(main), 7),
            companions: comp.iter().map(|c| (o(*c), 2)).collect(),
            trace: Some((o(trace), 1)),
            root: p.root[root],
        };
        ScatteredDeposits {
            kinds: vec![
                kind(30, 40, 80, 6, 0, &[1], 4, 0),
                kind(30, 40, 80, 6, 1, &[0], 5, 1),
                kind(20, 20, 50, 8, 2, &[3], 6, 2),
                kind(20, 16, 44, 8, 3, &[2], 7, 3),
                kind(10, 5, 28, 10, 0, &[2, 1], 6, 4),
            ],
            presence_percent: 65,
        }
    }
}

impl DepositSource for ScatteredDeposits {
    fn kinds(&self) -> &[DepositKind] {
        &self.kinds
    }

    fn anchors_in(
        &self,
        seed: i64,
        height: &dyn HeightSource,
        x0: i64,
        z0: i64,
        x1: i64,
        z1: i64,
    ) -> Vec<Deposit> {
        let total: u64 = self.kinds.iter().map(|k| u64::from(k.weight)).sum();
        let mut out = Vec::new();
        for gz in z0.div_euclid(CELL)..=z1.div_euclid(CELL) {
            for gx in x0.div_euclid(CELL)..=x1.div_euclid(CELL) {
                let h = hash2(seed, 0x301, gx, gz);
                if below(h, 100) >= self.presence_percent {
                    continue;
                }
                let span = (CELL - 2 * MARGIN) as u64;
                let x = gx * CELL + MARGIN + below(hash2(seed, 0x302, gx, gz), span) as i64;
                let z = gz * CELL + MARGIN + below(hash2(seed, 0x303, gx, gz), span) as i64;
                if !(x0..=x1).contains(&x) || !(z0..=z1).contains(&z) {
                    continue;
                }
                let mut roll = below(hash2(seed, 0x304, gx, gz), total);
                let Some(kind) = self.kinds.iter().position(|k| {
                    let hit = roll < u64::from(k.weight);
                    roll = roll.saturating_sub(u64::from(k.weight));
                    hit
                }) else {
                    continue;
                };
                let k = &self.kinds[kind];
                let surface = height.surface(seed, x, z);
                let top = (surface - 4).min(k.y_max);
                if top < k.y_min {
                    continue;
                }
                let y =
                    k.y_min + below(hash2(seed, 0x305, gx, gz), (top - k.y_min + 1) as u64) as i64;
                out.push(Deposit { x, y, z, kind });
            }
        }
        out
    }
}

impl Deposit {
    /// 矿体内一格应放的方块；不在矿体内返回 `None`。中心为矿根。
    pub fn block_at(
        &self,
        seed: i64,
        kinds: &[DepositKind],
        x: i64,
        y: i64,
        z: i64,
    ) -> Option<BlockId> {
        let k = &kinds[self.kind];
        let (dx, dy, dz) = (x - self.x, y - self.y, z - self.z);
        if (dx, dy, dz) == (0, 0, 0) {
            return Some(k.root);
        }
        let (r, ry) = (k.radius, (k.radius * 2 / 3).max(2));
        let scaled = ((dx * dx + dz * dz) * ry * ry + dy * dy * r * r) * 100;
        let jitter = 55 + below(hash3(seed, 0x306, x, y, z), 46) as i64;
        if scaled > r * r * ry * ry * jitter {
            return None;
        }
        Some(k.pick(hash3(seed, 0x307, x, y, z)))
    }

    /// 地表露头：矿床正上方少量地表列，内含主矿。仅出现在海平面以上。
    pub fn outcrop_columns(&self, seed: i64, height: &dyn HeightSource) -> Vec<(i64, i64)> {
        let mut cols = Vec::new();
        for i in 0..4u64 {
            let h = hash3(seed, 0x308, self.x, self.z, i as i64);
            let (dx, dz) = (
                below(h, 7) as i64 - 3,
                below(h.rotate_left(32), 7) as i64 - 3,
            );
            let (x, z) = (self.x + dx, self.z + dz);
            if height.surface(seed, x, z) > SEA_LEVEL && !cols.contains(&(x, z)) {
                cols.push((x, z));
            }
        }
        cols
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::terrain::LayeredTerrain;

    fn default_table() -> ScatteredDeposits {
        let mut reg = mw_world::Registry::new();
        ScatteredDeposits::native_default(&Palette::register(&mut reg).unwrap())
    }

    struct Flat;
    impl HeightSource for Flat {
        fn surface(&self, _seed: i64, _x: i64, _z: i64) -> i64 {
            SEA_LEVEL + 10
        }
    }

    /// 露头偏移 dx、dz 各自独立，且都覆盖 -3..=3 全部七个取值（旧实现 dz 恒为 -3）。
    #[test]
    fn outcrop_offsets_are_independent_on_both_axes() {
        let (mut xs, mut zs) = (
            std::collections::BTreeSet::new(),
            std::collections::BTreeSet::new(),
        );
        for i in 0..200 {
            let d = Deposit {
                x: i * 97,
                y: 30,
                z: -i * 61,
                kind: 0,
            };
            for (x, z) in d.outcrop_columns(9, &Flat) {
                xs.insert(x - d.x);
                zs.insert(z - d.z);
            }
        }
        let all: std::collections::BTreeSet<i64> = (-3..=3).collect();
        assert_eq!(xs, all);
        assert_eq!(zs, all);
    }

    #[test]
    fn anchors_respect_spacing_and_depth() {
        let (src, ter) = (default_table(), LayeredTerrain::default());
        let a = src.anchors_in(4, &ter, -1000, -1000, 1000, 1000);
        assert!(a.len() > 20);
        for (i, p) in a.iter().enumerate() {
            let k = &src.kinds[p.kind];
            assert!((k.y_min..=k.y_max).contains(&p.y));
            assert!(p.y <= ter.surface(4, p.x, p.z) - 4);
            for q in &a[i + 1..] {
                assert!((p.x - q.x).pow(2) + (p.z - q.z).pow(2) >= 32 * 32 - 1);
            }
        }
    }

    #[test]
    fn query_window_is_consistent() {
        let (src, ter) = (default_table(), LayeredTerrain::default());
        let all = src.anchors_in(9, &ter, -500, -500, 500, 500);
        let part = src.anchors_in(9, &ter, -100, -100, 100, 100);
        for p in &part {
            assert!(all.contains(p));
        }
        assert_eq!(
            part.len(),
            all.iter()
                .filter(|p| p.x.abs() <= 100 && p.z.abs() <= 100)
                .count()
        );
    }

    #[test]
    fn body_has_root_and_bounded_extent() {
        let src = default_table();
        let d = Deposit {
            x: 0,
            y: 30,
            z: 0,
            kind: 0,
        };
        assert_eq!(d.block_at(1, &src.kinds, 0, 30, 0), Some(src.kinds[0].root));
        assert_eq!(d.block_at(1, &src.kinds, 7, 30, 0), None);
        let n = (-6..=6)
            .flat_map(|x| (-6..=6).flat_map(move |z| (24..=36).map(move |y| (x, y, z))))
            .filter(|(x, y, z)| d.block_at(1, &src.kinds, *x, *y, *z).is_some())
            .count();
        assert!(n > 100, "{n}");
    }
}
