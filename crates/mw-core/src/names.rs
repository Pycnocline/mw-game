//! 指令里填的标准名：`命名空间:名字`，省略命名空间时是 [`DEFAULT_NAMESPACE`]。
//!
//! 物品表的键不带命名空间（`tnt`），方块表的名称带（`base:tnt`）；两种写法经 [`bare_name`]
//! 归一后比较。这里只做字符串匹配，不认识任何注册表：调用方把候选整理成 [`Named`] 传进来。

/// 省略命名空间时补上的那个。
pub const DEFAULT_NAMESPACE: &str = "base";

/// 归一成比较用的写法：去掉首尾空白、转小写、去掉默认命名空间。
pub fn bare_name(word: &str) -> String {
    let w = word.trim().to_lowercase();
    match w.split_once(':') {
        Some((DEFAULT_NAMESPACE, rest)) => rest.to_owned(),
        _ => w,
    }
}

/// 补全命名空间后的标准名：`tnt` 与 `Base:TNT` 都得到 `base:tnt`。
pub fn standard_name(key: &str) -> String {
    let bare = bare_name(key);
    if bare.contains(':') {
        bare
    } else {
        format!("{DEFAULT_NAMESPACE}:{bare}")
    }
}

/// 一个可以填进指令的东西。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Named {
    /// 标准名。
    pub id: String,
    /// 当前语言下的显示名，没有时为空。
    pub label: String,
}

impl Named {
    /// `key` 带不带默认命名空间都可以。
    pub fn new(key: &str, label: impl Into<String>) -> Self {
        Self {
            id: standard_name(key),
            label: label.into(),
        }
    }

    fn bare(&self) -> &str {
        self.id
            .strip_prefix(DEFAULT_NAMESPACE)
            .and_then(|rest| rest.strip_prefix(':'))
            .unwrap_or(&self.id)
    }

    /// 0 完全相同，1 开头相同，2 中间包含；对不上返回 `None`。`word` 须已归一。
    fn rank(&self, word: &str) -> Option<u8> {
        let (key, label) = (self.bare(), self.label.to_lowercase());
        if key == word || label == word {
            Some(0)
        } else if key.starts_with(word) || label.starts_with(word) {
            Some(1)
        } else {
            (key.contains(word) || label.contains(word)).then_some(2)
        }
    }
}

/// 标准名或显示名与 `word` 完全相同的那个（不分大小写）。标准名优先于显示名。
pub fn find<'a>(list: &'a [Named], word: &str) -> Option<&'a Named> {
    let w = bare_name(word);
    list.iter()
        .find(|n| n.bare() == w)
        .or_else(|| list.iter().find(|n| n.label.to_lowercase() == w))
}

/// 边输入边找：完全相同的在前，其次开头相同，再次中间包含；同一档里名字短的在前。
pub fn search<'a>(list: &'a [Named], word: &str, limit: usize) -> Vec<&'a Named> {
    let w = bare_name(word);
    if w.is_empty() {
        return Vec::new();
    }
    let mut hits: Vec<(u8, &Named)> = list
        .iter()
        .filter_map(|n| n.rank(&w).map(|r| (r, n)))
        .collect();
    hits.sort_by(|a, b| (a.0, a.1.id.len(), &a.1.id).cmp(&(b.0, b.1.id.len(), &b.1.id)));
    hits.into_iter().take(limit).map(|(_, n)| n).collect()
}

/// 写错时的提示：有包含关系的直接用，没有就按拼写差几个字母来找。
pub fn closest<'a>(list: &'a [Named], word: &str, limit: usize) -> Vec<&'a Named> {
    let hits = search(list, word, limit);
    if !hits.is_empty() {
        return hits;
    }
    let w: Vec<char> = bare_name(word).chars().collect();
    // 五个字母起容两步，相邻两字母写反也算两步。
    let allowed = ((w.len() + 1) / 3).max(1);
    let mut near: Vec<(usize, &Named)> = list
        .iter()
        .filter_map(|n| {
            let distance = |s: &str| edits(&w, &s.to_lowercase());
            let label = (!n.label.is_empty()).then(|| distance(&n.label));
            let d = label.map_or(distance(n.bare()), |l| l.min(distance(n.bare())));
            (d <= allowed && d < w.len()).then_some((d, n))
        })
        .collect();
    near.sort_by(|a, b| (a.0, &a.1.id).cmp(&(b.0, &b.1.id)));
    near.into_iter().take(limit).map(|(_, n)| n).collect()
}

/// 编辑距离：增、删、改一个字各算一步。
fn edits(a: &[char], b: &str) -> usize {
    let mut row: Vec<usize> = (0..=a.len()).collect();
    for (j, cb) in b.chars().enumerate() {
        let mut diagonal = row[0];
        row[0] = j + 1;
        for (i, &ca) in a.iter().enumerate() {
            let next = (diagonal + usize::from(ca != cb))
                .min(row[i] + 1)
                .min(row[i + 1] + 1);
            diagonal = row[i + 1];
            row[i + 1] = next;
        }
    }
    row[a.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list() -> Vec<Named> {
        vec![
            Named::new("tnt", "炸药"),
            Named::new("tnt_lit", ""),
            Named::new("stone", "石头"),
            Named::new("base:stone_slab", "石半砖"),
        ]
    }

    fn ids(found: Vec<&Named>) -> Vec<&str> {
        found.iter().map(|n| n.id.as_str()).collect()
    }

    #[test]
    fn namespace_is_optional_and_case_is_ignored() {
        assert_eq!(standard_name("Base:TNT"), "base:tnt");
        assert_eq!(standard_name("tnt"), "base:tnt");
        assert_eq!(standard_name("other:tnt"), "other:tnt");
        for word in ["tnt", "TNT", "base:Tnt", "炸药"] {
            assert_eq!(find(&list(), word).unwrap().id, "base:tnt", "{word}");
        }
        assert!(find(&list(), "other:tnt").is_none());
    }

    #[test]
    fn search_matches_both_languages() {
        let list = list();
        assert_eq!(
            ids(search(&list, "base:st", 9)),
            ["base:stone", "base:stone_slab"]
        );
        assert_eq!(
            ids(search(&list, "石", 9)),
            ["base:stone", "base:stone_slab"]
        );
        assert_eq!(ids(search(&list, "slab", 9)), ["base:stone_slab"]);
        assert!(search(&list, "base:", 9).is_empty());
    }

    #[test]
    fn typos_get_the_closest_name() {
        assert_eq!(ids(closest(&list(), "base:stnoe", 9)), ["base:stone"]);
        assert_eq!(ids(closest(&list(), "tmt", 1)), ["base:tnt"]);
        assert!(closest(&list(), "q", 9).is_empty());
    }
}
