//! 矿床（ore.md 第 1、2 节）：按种子散点、带最小间距，不用固定网格。
//! 每个矿床有矿体（可采）、矿根（中心一块）和地表露头。

use crate::hash::{below, hash2, hash3};
use crate::palette::{BlockId, Palette};
use crate::terrain::HeightSource;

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
    /// 地表露头的方块与列数。`None` 沿用旧规则：写主矿方块、最多 4 列。
    pub outcrop: Option<Outcrop>,
}

/// 某种矿床的地表露头。列数待平衡。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Outcrop {
    pub block: BlockId,
    pub count: usize,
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
            outcrop: None,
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
    /// 椭球体判定：格 (x, y, z) 是否在矿体内（不含矿根的特判），含边界抖动。
    fn in_body(&self, seed: i64, k: &DepositKind, x: i64, y: i64, z: i64) -> bool {
        let (dx, dy, dz) = (x - self.x, y - self.y, z - self.z);
        let (r, ry) = (k.radius, (k.radius * 2 / 3).max(2));
        let scaled = ((dx * dx + dz * dz) * ry * ry + dy * dy * r * r) * 100;
        // 抖动最大 100：超过这个界限的格不必再算散列。
        scaled <= r * r * ry * ry * 100
            && scaled <= r * r * ry * ry * (55 + below(hash3(seed, 0x306, x, y, z), 46) as i64)
    }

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
        if (x - self.x, y - self.y, z - self.z) == (0, 0, 0) {
            return Some(k.root);
        }
        self.in_body(seed, k, x, y, z)
            .then(|| k.pick(hash3(seed, 0x307, x, y, z)))
    }

    /// 矿体的格数（含矿根），即 `block_at` 返回 `Some` 的格数，不挖不放任何方块。
    pub fn body_cells(&self, seed: i64, kinds: &[DepositKind]) -> u64 {
        let k = &kinds[self.kind];
        let r = k.radius;
        let mut n = 1;
        for y in self.y - r..=self.y + r {
            for z in self.z - r..=self.z + r {
                for x in self.x - r..=self.x + r {
                    n += u64::from(
                        (x, y, z) != (self.x, self.y, self.z) && self.in_body(seed, k, x, y, z),
                    );
                }
            }
        }
        n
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
