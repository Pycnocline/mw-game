//! 以区块或方块坐标为键的表。读写每一格方块都要先查它，所以用几次乘法的哈希代替标准库的防碰撞哈希。
//!
//! 遍历次序仍不可依赖，凡影响结果的地方照旧先排序。

use std::collections::HashMap;
use std::hash::{BuildHasherDefault, Hasher};

use crate::coords::{BlockPos, ChunkPos};

/// 键为区块坐标的哈希表。
pub(crate) type ChunkMap<V> = HashMap<ChunkPos, V, BuildHasherDefault<PosHasher>>;

/// 键为方块坐标的哈希表，给逐格查询很频繁的地方用。遍历次序不可依赖。
pub type PosMap<V> = HashMap<BlockPos, V, BuildHasherDefault<PosHasher>>;

/// 只为三个坐标分量设计的哈希。
#[derive(Clone, Copy, Debug, Default)]
pub struct PosHasher(u64);

impl Hasher for PosHasher {
    #[inline]
    fn write_i32(&mut self, v: i32) {
        self.0 = (self.0.rotate_left(26) ^ u64::from(v as u32)).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    #[inline]
    fn write_i64(&mut self, v: i64) {
        self.0 = (self.0.rotate_left(26) ^ v as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }

    fn write(&mut self, bytes: &[u8]) {
        bytes.iter().for_each(|&b| self.write_i32(i32::from(b)));
    }

    /// 乘法只让高位充分混合，表用低位选桶，所以把高位折下来再混一次。
    #[inline]
    fn finish(&self) -> u64 {
        let h = (self.0 ^ (self.0 >> 32)).wrapping_mul(0xD6E8_FEB8_6659_FD93);
        h ^ (h >> 32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::hash::{BuildHasher, Hash};

    /// 同一桶里最多的键数。随机散布时这个装填率下约为 6 到 8。
    fn fullest<K: Hash>(keys: impl Iterator<Item = K>, buckets: u64) -> usize {
        let build = BuildHasherDefault::<PosHasher>::default();
        let mut seen: HashMap<u64, usize> = HashMap::new();
        keys.for_each(|k| *seen.entry(build.hash_one(k) % buckets).or_default() += 1);
        seen.into_values().max().unwrap_or(0)
    }

    #[test]
    fn blocks_spread_over_the_table() {
        // 密铺一层、隔三格一台、沿一条线。
        for (step, wide) in [(1, 181), (3, 181), (1, 32_768)] {
            let cells = (0..32_768)
                .map(|i| BlockPos::new(i % wide * step - 90, 64, i / wide * step + 1_000));
            assert!(fullest(cells, 1 << 15) <= 10, "间隔 {step} 宽 {wide}");
        }
    }

    #[test]
    fn neighbouring_and_far_chunks_spread_over_the_table() {
        for (cx, cz) in [(0, 0), (-40, 25), (100_000, -100_000)] {
            let near = (0..64 * 8 * 64)
                .map(|i| ChunkPos::new(cx + i % 64 - 32, i / 4096 - 4, cz + i / 64 % 64 - 32));
            assert!(fullest(near, 1 << 15) <= 10, "成片加载的区块挤在一起");
        }
        // 只在一个方向上铺开，或间隔很大。
        for step in [1, 16, 256, 4096] {
            for axis in 0..3 {
                let line = (0..4096).map(|i| {
                    let mut c = [3, -2, 7];
                    c[axis] += (i - 2048) * step;
                    ChunkPos::new(c[0], c[1], c[2])
                });
                assert!(fullest(line, 1 << 12) <= 10, "间隔 {step} 轴 {axis}");
            }
        }
    }
}
