//! 取芯：手持区域取芯钻右键矿根，取得同级的区域样本。单机与服务端共用这条规则。
//!
//! 样本不被解析炉消耗，取一次长期可用；一次给三份，正好喂满三级压缩环。

/// 一次取到的样本份数。
pub const CORE_SAMPLE_COUNT: u32 = 3;

/// 手持物与目标方块能取芯时，返回取到的样本物品键（裸名）。
pub fn core_sample(held: &str, block: &str) -> Option<String> {
    let held = held.strip_prefix("base:").unwrap_or(held);
    let tier: u8 = held.strip_prefix("core_drill_t")?.parse().ok()?;
    let root = block.strip_prefix("base:").unwrap_or(block);
    ((1..=7).contains(&tier) && root.starts_with("ore_root_"))
        .then(|| format!("region_sample_t{tier}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_drill_on_an_ore_root_yields_its_own_tier() {
        assert_eq!(
            core_sample("core_drill_t3", "base:ore_root_2").as_deref(),
            Some("region_sample_t3")
        );
        assert_eq!(core_sample("core_drill_t3", "base:ore_iron"), None);
        assert_eq!(core_sample("wrench", "base:ore_root_2"), None);
        assert_eq!(core_sample("core_drill_t9", "base:ore_root_2"), None);
    }
}
