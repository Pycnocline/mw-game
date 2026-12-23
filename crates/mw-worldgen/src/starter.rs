//! 开局矿：出生点旁边补一处又浅又大的矿床，够做出第一条产线。
//!
//! 天然矿床散得很稀，露头常常只有一两块、还在树下，走遍一百多格也未必碰得上。
//! 补的矿床和保底特产记在同一份记录里（序号从 [`STARTER_BASE`] 起），存档和服务端照样恢复，
//! 没有这种记录的旧世界不变。

use crate::guarantee::d2;
use crate::ores::{Deposit, DepositKind, DepositSource, Outcrop, ScatteredDeposits};
use crate::outcrop::MAX_OUTCROP_COLUMNS;
use crate::palette::{BlockId, Palette};
use crate::specialty::Override;
use crate::terrain::{HeightSource, SEA_LEVEL};
use crate::WorldGen;

/// 开局矿在保底记录里的序号起点，往上加矿石序号。
pub(crate) const STARTER_BASE: usize = 1000;
/// 矿体半径，格。
const RADIUS: i64 = 5;
/// 矿心在地表下几格。矿体上下各三格，顺着露头挖几下就到。
const DEPTH: i64 = 6;

/// 一处开局矿要补的东西。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StarterOre {
    /// 矿石的方块名，如 `base:ore_copper`。
    pub block: String,
    /// 离出生点的水平距离，格。
    pub distance: i64,
}

/// 保底记录里的开局矿：`(矿石方块, x, z)`。
pub fn starter_sites(palette: &Palette, overrides: &[Override]) -> Vec<(BlockId, i64, i64)> {
    overrides
        .iter()
        .filter_map(|o| {
            let ore = o.specialty.checked_sub(STARTER_BASE)?;
            Some((*palette.ore.get(ore)?, o.x, o.z))
        })
        .collect()
}

/// 为 `at` 处的出生点选开局矿的位置。四周全是水时退回朝东，不因此换出生点。
pub(crate) fn plan(wg: &WorldGen, at: (i64, i64), ores: &[StarterOre]) -> Vec<Override> {
    const DIRS: [(i64, i64); 8] = [
        (10, 0),
        (7, 7),
        (0, 10),
        (-7, 7),
        (-10, 0),
        (-7, -7),
        (0, -10),
        (7, -7),
    ];
    let mut taken: Vec<(i64, i64)> = Vec::new();
    let mut out = Vec::new();
    for (n, want) in ores.iter().enumerate() {
        let Some(block) = wg.palette.ore_named(&want.block) else {
            continue;
        };
        let Some(ore) = wg.palette.ore.iter().position(|b| *b == block) else {
            continue;
        };
        // 按种子轮着换朝向，几种矿彼此错开。
        let first = (wg.seed.unsigned_abs() % 8) as usize + n * 3;
        let spot = |i: usize| {
            let (dx, dz) = DIRS[(first + i) % 8];
            (
                at.0 + dx * want.distance / 10,
                at.1 + dz * want.distance / 10,
            )
        };
        let dry = |c: &(i64, i64)| {
            taken.iter().all(|t| d2(*t, *c) > (RADIUS * 4).pow(2))
                && [(0, 0), (-3, -3), (-3, 3), (3, -3), (3, 3)]
                    .iter()
                    .all(|(a, b)| wg.height.surface(wg.seed, c.0 + a, c.1 + b) > SEA_LEVEL + 1)
        };
        let (x, z) = (0..8).map(spot).find(dry).unwrap_or_else(|| spot(0));
        taken.push((x, z));
        out.push(Override {
            specialty: STARTER_BASE + ore,
            x,
            z,
        });
    }
    out
}

/// 天然矿床表外加开局矿。
struct WithStarters {
    inner: Box<dyn DepositSource>,
    kinds: Vec<DepositKind>,
    /// `(x, z, 种类下标)`。
    extra: Vec<(i64, i64, usize)>,
}

impl DepositSource for WithStarters {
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
        let mut out = self.inner.anchors_in(seed, height, x0, z0, x1, z1);
        let inside =
            |&&(x, z, _): &&(i64, i64, usize)| (x0..=x1).contains(&x) && (z0..=z1).contains(&z);
        out.extend(self.extra.iter().filter(inside).map(|&(x, z, kind)| {
            let y = height.surface(seed, x, z) - DEPTH;
            Deposit { x, y, z, kind }
        }));
        out
    }
}

/// 把记录里的开局矿装进生成器；没有这类记录时什么都不做。
pub(crate) fn install(wg: &mut WorldGen, overrides: &[Override]) {
    let sites = starter_sites(&wg.palette, overrides);
    if sites.is_empty() {
        return;
    }
    let empty = Box::new(ScatteredDeposits {
        kinds: Vec::new(),
        presence_percent: 0,
    });
    let inner = std::mem::replace(&mut wg.deposits, empty);
    let mut kinds = inner.kinds().to_vec();
    let mut extra = Vec::new();
    for (block, x, z) in sites {
        let Some(&root) = wg.palette.root.first() else {
            continue;
        };
        extra.push((x, z, kinds.len()));
        kinds.push(DepositKind {
            weight: 0,
            y_min: 1,
            y_max: i64::MAX,
            radius: RADIUS,
            main: (block, 1),
            companions: Vec::new(),
            trace: None,
            root,
            outcrop: Some(Outcrop {
                block,
                count: MAX_OUTCROP_COLUMNS,
            }),
        });
    }
    wg.deposits = Box::new(WithStarters {
        inner,
        kinds,
        extra,
    });
}
