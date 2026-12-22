//! 新世界的种子：随机生成和输入文字解析。

/// 新世界的种子：环境变量 `MW_SEED`，否则取当前时间打散成完整的 64 位。
pub fn fresh_seed() -> i64 {
    std::env::var("MW_SEED")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or_else(|| {
            let nanos = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(2026, |d| d.as_nanos() as u64);
            scramble(nanos) as i64
        })
}

/// 把时间戳打散成均匀的 64 位（splitmix64 的终结步），相邻时刻得到差别很大的种子。
fn scramble(mut z: u64) -> u64 {
    z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    z ^ (z >> 31)
}

/// 新建页输入的种子文字：留空随机，数字按整数，其他文字取哈希；数字超出 64 位范围返回 `None`。
pub fn seed_from_input(text: &str) -> Option<i64> {
    if text.trim().is_empty() {
        Some(fresh_seed())
    } else {
        mw_play::seed_from_text(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_seeds_follow_the_documented_rules() {
        assert_eq!(seed_from_input("-17"), Some(-17));
        assert_eq!(seed_from_input("9223372036854775807"), Some(i64::MAX));
        assert_eq!(seed_from_input("9223372036854775808"), None);
        assert_eq!(seed_from_input("风车"), seed_from_input(" 风车 "));
        assert_ne!(seed_from_input("风车"), seed_from_input("磨坊"));
        assert!(seed_from_input("  ").is_some());
    }

    #[test]
    fn random_seeds_use_more_than_31_bits() {
        assert_ne!(scramble(1) >> 40, scramble(2) >> 40);
        let wide = (0u64..64).map(scramble).any(|s| s >> 31 != 0);
        assert!(wide);
    }
}
