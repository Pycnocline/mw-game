//! 地表露头的位置。露头只表示地下矿床的水平位置，不挖空：写入列的最高实心格。

use crate::hash::{below, hash3};
use crate::ores::{Deposit, DepositKind};
use crate::terrain::{HeightSource, SEA_LEVEL};

/// 旧规则（无露头设置的矿床）的候选列数。
const LEGACY_CANDIDATES: u64 = 4;
/// 新规则每种矿床最多的露头列数。候选列取 `count + EXTRA` 个，以便有列落水或重复时仍凑得够数。
pub const MAX_OUTCROP_COLUMNS: usize = 8;
const EXTRA: u64 = 2;

impl Deposit {
    /// 旧规则：4 个候选列，合格且不重复的全部保留，内含主矿。仅出现在海平面以上。
    pub fn outcrop_columns(&self, seed: i64, height: &dyn HeightSource) -> Vec<(i64, i64)> {
        self.pick_columns(seed, height, LEGACY_CANDIDATES, usize::MAX)
    }

    /// 按矿床种类的露头设置取列：没有设置走旧规则，否则按顺序取前 `count` 个合格且不重复的候选列
    /// （候选 `0..count + 2`）。偏移取自同一散列的两段：x 取高位，z 取旋转 32 位后的高位。
    pub fn columns(
        &self,
        seed: i64,
        height: &dyn HeightSource,
        kinds: &[DepositKind],
    ) -> Vec<(i64, i64)> {
        match kinds[self.kind].outcrop {
            None => self.outcrop_columns(seed, height),
            Some(o) => {
                let n = o.count.min(MAX_OUTCROP_COLUMNS);
                self.pick_columns(seed, height, n as u64 + EXTRA, n)
            }
        }
    }

    /// 这种矿床的露头写什么方块。
    pub fn outcrop_block(&self, kinds: &[DepositKind]) -> crate::palette::BlockId {
        let k = &kinds[self.kind];
        k.outcrop.map_or(k.main.0, |o| o.block)
    }

    fn pick_columns(
        &self,
        seed: i64,
        height: &dyn HeightSource,
        candidates: u64,
        limit: usize,
    ) -> Vec<(i64, i64)> {
        let mut cols = Vec::new();
        for i in 0..candidates {
            if cols.len() >= limit {
                break;
            }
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
    use crate::palette::BlockId;
    use std::collections::BTreeSet;

    struct Flat;
    impl HeightSource for Flat {
        fn surface(&self, _seed: i64, _x: i64, _z: i64) -> i64 {
            SEA_LEVEL + 10
        }
    }

    fn kind(outcrop: Option<(u32, usize)>) -> DepositKind {
        DepositKind {
            weight: 1,
            y_min: 5,
            y_max: 20,
            radius: 6,
            main: (BlockId(1), 1),
            companions: vec![],
            trace: None,
            root: BlockId(2),
            outcrop: outcrop.map(|(b, count)| crate::ores::Outcrop {
                block: BlockId(b),
                count,
            }),
        }
    }

    /// 露头偏移 dx、dz 各自独立，且都覆盖 -3..=3 全部七个取值（旧实现 dz 恒为 -3）。
    #[test]
    fn outcrop_offsets_are_independent_on_both_axes() {
        let (mut xs, mut zs) = (BTreeSet::new(), BTreeSet::new());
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
        let all: BTreeSet<i64> = (-3..=3).collect();
        assert_eq!((xs, zs), (all.clone(), all));
    }

    #[test]
    fn counted_columns_fill_the_count_and_unset_kinds_keep_the_old_rule() {
        let kinds = [kind(None), kind(Some((77, 3)))];
        for i in 0..100 {
            let at = |kind| Deposit {
                x: i * 31 - 1000,
                y: 9,
                z: 700 - i * 17,
                kind,
            };
            assert_eq!(
                at(0).columns(5, &Flat, &kinds),
                at(0).outcrop_columns(5, &Flat)
            );
            assert_eq!(at(0).outcrop_block(&kinds), BlockId(1));
            let cols = at(1).columns(5, &Flat, &kinds);
            assert_eq!(cols.len(), 3);
            assert_eq!(at(1).outcrop_block(&kinds), BlockId(77));
        }
    }
}
