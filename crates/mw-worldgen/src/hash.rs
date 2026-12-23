//! 稳定的整数散列与种子转换。结果只取决于输入，与平台、线程、调用顺序无关。

/// 生成器版本。算法或参数的任何不兼容改动都要递增。
pub const GENERATOR_VERSION: u32 = 1;

// v2 生成器保留盐值段（调用散列/噪声时必须显式传入 `version = 2`，不与 v1 混用）：
// - `0xD00..=0xDFF`：地表地貌省与 3D 雕刻
// - `0xE00..=0xEFF`：地下地质带与洞穴原型
// - `0xF00..=0xF3F`：地表-地下耦合入口

fn mix64(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// 由指定生成器版本、种子、用途标识和三个整数坐标得到 64 位散列。
pub fn hash3_versioned(version: u32, seed: i64, purpose: u32, x: i64, y: i64, z: i64) -> u64 {
    let mut h = mix64(seed as u64 ^ ((u64::from(purpose) << 32) | u64::from(version)));
    h = mix64(h ^ x as u64);
    h = mix64(h ^ y as u64);
    mix64(h ^ z as u64)
}

/// 由指定生成器版本、种子、用途标识和两个水平坐标得到 64 位散列。
pub fn hash2_versioned(version: u32, seed: i64, purpose: u32, x: i64, z: i64) -> u64 {
    hash3_versioned(version, seed, purpose, x, 0, z)
}

/// 散列的中间状态：逐个吃进坐标。相邻格点的前几个坐标相同，可以共用前面几步。
/// 依次吃进 x、y、z 与 [`hash3`] 结果相同。
#[derive(Clone, Copy)]
pub(crate) struct Partial(u64);

impl Partial {
    #[cfg(test)]
    pub fn new(seed: i64, purpose: u32) -> Self {
        Self::new_versioned(GENERATOR_VERSION, seed, purpose)
    }

    /// 按显式指定的生成器版本初始化散列中间状态。
    pub(crate) fn new_versioned(version: u32, seed: i64, purpose: u32) -> Self {
        let tag = (u64::from(purpose) << 32) | u64::from(version);
        Partial(mix64(seed as u64 ^ tag))
    }

    pub fn with(self, v: i64) -> Self {
        Partial(mix64(self.0 ^ v as u64))
    }

    pub fn value(self) -> u64 {
        self.0
    }
}

/// 由种子、用途标识和三个整数坐标得到 64 位散列。
pub fn hash3(seed: i64, purpose: u32, x: i64, y: i64, z: i64) -> u64 {
    hash3_versioned(GENERATOR_VERSION, seed, purpose, x, y, z)
}

pub fn hash2(seed: i64, purpose: u32, x: i64, z: i64) -> u64 {
    hash3(seed, purpose, x, 0, z)
}

/// 取 0..n 的均匀整数（n > 0）。
pub fn below(h: u64, n: u64) -> u64 {
    ((u128::from(h) * u128::from(n)) >> 64) as u64
}

/// 文字种子转换为 64 位整数，使用 FNV-1a。纯数字按十进制整数解析，越界返回 `None`。
pub fn seed_from_text(text: &str) -> Option<i64> {
    let t = text.trim();
    let digits = t.strip_prefix('-').unwrap_or(t);
    if !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()) {
        return t.parse::<i64>().ok();
    }
    let mut h: u64 = 0xCBF2_9CE4_8422_2325;
    for b in t.bytes() {
        h = (h ^ u64::from(b)).wrapping_mul(0x0000_0100_0000_01B3);
    }
    Some(h as i64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hash_is_pure_and_sensitive() {
        assert_eq!(hash2(7, 1, 3, -4), hash2(7, 1, 3, -4));
        assert_ne!(hash2(7, 1, 3, -4), hash2(7, 2, 3, -4));
        assert_ne!(hash2(7, 1, 3, -4), hash2(7, 1, -4, 3));
    }

    #[test]
    fn partial_hash_matches_the_whole() {
        let p = Partial::new(-9, 5).with(-3).with(12).with(7);
        assert_eq!(p.value(), hash3(-9, 5, -3, 12, 7));
    }

    #[test]
    fn below_stays_in_range() {
        for i in 0..1000 {
            assert!(below(hash2(1, 1, i, 0), 7) < 7);
        }
    }

    #[test]
    fn text_seed_rules() {
        assert_eq!(seed_from_text("-17"), Some(-17));
        assert_eq!(seed_from_text("9223372036854775807"), Some(i64::MAX));
        assert_eq!(seed_from_text("9223372036854775808"), None);
        assert_eq!(seed_from_text("hello"), seed_from_text(" hello "));
        assert_ne!(seed_from_text("hello"), seed_from_text("world"));
    }

    #[test]
    fn versioned_hash_matches_v1_and_separates_versions() {
        assert_eq!(
            hash3_versioned(GENERATOR_VERSION, 42, 7, -3, 12, 9),
            hash3(42, 7, -3, 12, 9)
        );
        assert_eq!(
            hash2_versioned(GENERATOR_VERSION, 42, 7, -3, 9),
            hash2(42, 7, -3, 9)
        );
        assert_ne!(
            hash3_versioned(1, 42, 7, -3, 12, 9),
            hash3_versioned(2, 42, 7, -3, 12, 9)
        );
        assert_ne!(
            hash2_versioned(1, 42, 7, -3, 9),
            hash2_versioned(2, 42, 7, -3, 9)
        );
    }

    #[test]
    fn partial_new_versioned_matches_hash3_versioned() {
        let p1 = Partial::new_versioned(1, -9, 5).with(-3).with(12).with(7);
        let p2 = Partial::new_versioned(2, -9, 5).with(-3).with(12).with(7);
        assert_eq!(p1.value(), hash3(-9, 5, -3, 12, 7));
        assert_eq!(p2.value(), hash3_versioned(2, -9, 5, -3, 12, 7));
        assert_ne!(p1.value(), p2.value());
    }
}
