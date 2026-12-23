//! 炸下来的东西：每四格留一格，同一步里同种物品并成几堆，不铺满一地。

use crate::Pos;
use mw_runtime::hash_bits;
use std::collections::BTreeMap;

/// 平均每几格留下一份掉落。炸药开山快，但拿到的料比挖掘少。
const KEEP_ONE_IN: u32 = 4;
/// 一步里同种物品至多几堆，再多的算炸碎了。
const PILES: u32 = 2;

/// 一步里炸出来的掉落，物品用宿主自己的编号。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Spoils {
    kept: BTreeMap<u32, Vec<Pos>>,
}

impl Spoils {
    /// `pos` 处炸掉的方块本该掉 `item`；留不留由位置决定，同一处每次都一样。
    pub fn add(&mut self, pos: Pos, item: u32) {
        let mix = pos.iter().fold(0x9E37_79B9_u32, |h, &v| {
            (h ^ hash_bits(v)).wrapping_mul(0x85EB_CA6B).rotate_left(13)
        });
        if (mix ^ (mix >> 15)) % KEEP_ONE_IN == 0 {
            self.kept.entry(item).or_default().push(pos);
        }
    }

    /// 并好的堆：落点、物品、件数，件数不超过 `max_stack`。落点是真炸过的格子。
    pub fn piles(self, max_stack: impl Fn(u32) -> u32) -> Vec<(Pos, u32, u32)> {
        let mut out = Vec::new();
        for (item, sites) in self.kept {
            let max = max_stack(item).max(1);
            let mut left = (sites.len() as u32).min(max * PILES);
            let piles = left.div_ceil(max);
            for n in 0..piles {
                let count = left.min(max);
                left -= count;
                let at = sites.len() * (2 * n as usize + 1) / (2 * piles as usize);
                out.push((sites[at], item, count));
            }
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_about_a_quarter_in_few_piles() {
        let mut few = Spoils::default();
        (0..400).for_each(|i| few.add([i % 20, i / 20, 3], 7));
        let piles = few.piles(|_| 64);
        let total: u32 = piles.iter().map(|p| p.2).sum();
        assert!((70..=128).contains(&total), "{total}");
        assert!(piles.len() <= 2);

        let mut many = Spoils::default();
        for i in 0..20_000 {
            many.add([i % 100, i / 100, 0], (i % 3) as u32);
        }
        let piles = many.piles(|_| 64);
        assert_eq!(piles.len(), 6);
        assert!(piles.iter().all(|p| p.2 == 64));
        assert!(Spoils::default().piles(|_| 64).is_empty());
    }
}
