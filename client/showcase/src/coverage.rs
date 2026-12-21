//! 玩法包与分区的对照：每个已装配的玩法包要么有分区，要么写在 `pending.txt` 里并说明原因。
//!
//! 这是“滚动”的保证：新包接入后，若既没有分区也没登记暂缓，生成就失败，CI 变红。
//! 暂缓清单里的包一旦被分区覆盖，也会失败，逼着把过期的行删掉。

use mw_play::{pack_manifests_for, PackConfig};
use std::collections::BTreeMap;

/// 暂缓清单，格式：每行 `包标识 原因`，`#` 开头为注释。
pub const PENDING: &str = include_str!("../pending.txt");

/// 当前分区实际覆盖的玩法包标识。新增分区时在这里登记。
pub const COVERED: &[&str] = &[
    "power",
    "machine",
    "farm",
    "husbandry",
    "combat",
    "logistics",
    "fluidfield",
    "structure",
    "vault",
    "endgame",
    "magic",
    "culture",
];

/// 解析暂缓清单为 标识 → 原因。
pub fn parse_pending(text: &str) -> BTreeMap<String, String> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .map(|l| match l.split_once(char::is_whitespace) {
            Some((id, why)) => (id.to_owned(), why.trim().to_owned()),
            None => (l.to_owned(), String::new()),
        })
        .collect()
}

/// 对照结果。
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Coverage {
    /// 已装配、没有分区、也没登记暂缓：必须修。
    pub missing: Vec<String>,
    /// 暂缓清单里写了、但其实已有分区覆盖或包已不存在：清单过期。
    pub stale: Vec<String>,
    /// 合法暂缓的包与原因。
    pub pending: Vec<(String, String)>,
}

impl Coverage {
    /// 是否通过。
    pub fn ok(&self) -> bool {
        self.missing.is_empty() && self.stale.is_empty()
    }
}

/// 以显式的包标识集合检查，便于测试。
pub fn check_ids(
    mounted: &[String],
    covered: &[&str],
    pending: &BTreeMap<String, String>,
) -> Coverage {
    let mut cov = Coverage::default();
    for id in mounted {
        if covered.contains(&id.as_str()) {
            continue;
        }
        match pending.get(id) {
            Some(why) => cov.pending.push((id.clone(), why.clone())),
            None => cov.missing.push(id.clone()),
        }
    }
    for id in pending.keys() {
        if covered.contains(&id.as_str()) || !mounted.contains(id) {
            cov.stale.push(id.clone());
        }
    }
    cov
}

/// 按当前装配的玩法包检查。
pub fn check(packs: &PackConfig) -> Result<Coverage, String> {
    let mounted: Vec<String> = pack_manifests_for(packs)?
        .iter()
        .map(|m| m.id.to_owned())
        .collect();
    Ok(check_ids(&mounted, COVERED, &parse_pending(PENDING)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ids(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn new_pack_without_zone_or_reason_fails() {
        let pending = parse_pending("farm 待做\n");
        let c = check_ids(&ids(&["power", "farm", "brand_new"]), &["power"], &pending);
        assert_eq!(c.missing, ["brand_new"]);
        assert!(!c.ok());
    }

    #[test]
    fn covered_pack_left_in_pending_is_stale() {
        let pending = parse_pending("power 旧原因\n");
        let c = check_ids(&ids(&["power"]), &["power"], &pending);
        assert_eq!(c.stale, ["power"]);
    }

    #[test]
    fn real_assembly_is_consistent() {
        let c = check(&PackConfig::default()).expect("默认装配可解析");
        assert!(c.ok(), "缺分区：{:?}，清单过期：{:?}", c.missing, c.stale);
    }
}
