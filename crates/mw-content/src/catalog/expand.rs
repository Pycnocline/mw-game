use super::check::valid;

// 清单是编辑工具的输入。限制独立展开的大小，避免错误的数字范围或笛卡尔积耗尽内存。
const MAX_IDS: usize = 65_536;

/// 只处理 id 列自己的语法。材料表、形态、轴与档位需要清单上下文，由调用方补充。
pub fn expand(listed_as: &str) -> Option<Vec<String>> {
    let input = listed_as.replace('`', "");
    let mut found = Vec::new();
    for raw in input.split('、').map(str::trim) {
        let values = if let Some((start, tail)) = raw.split_once('…') {
            let (end, count) = tail.split_once('（')?;
            let count = count
                .strip_suffix('）')?
                .trim()
                .strip_suffix('项')?
                .trim()
                .parse::<usize>()
                .ok()?;
            let ids = sequence(start, end)?;
            if count != ids.len() {
                return None;
            }
            ids
        } else if let Some((start, end)) = raw.split_once('至') {
            sequence(start, end)?
        } else {
            product(raw)?
        };
        if found.len() + values.len() > MAX_IDS {
            return None;
        }
        for id in values {
            let full = if id.contains(':') {
                id
            } else {
                format!("base:{id}")
            };
            if !valid(&full) {
                return None;
            }
            found.push(full);
        }
    }
    Some(found)
}

fn sequence(start: &str, end: &str) -> Option<Vec<String>> {
    fn parts(s: &str) -> Option<(&str, u32)> {
        let raw = s.trim().strip_prefix("base:").unwrap_or(s.trim());
        let prefix = raw.trim_end_matches(|c: char| c.is_ascii_digit());
        Some((prefix, raw[prefix.len()..].parse().ok()?))
    }
    let (prefix, lo) = parts(start)?;
    let (suffix, hi) = parts(end)?;
    if prefix != suffix && !(suffix.starts_with('_') && prefix.ends_with(suffix)) {
        return None;
    }
    Some(range(lo, hi)?.map(|n| format!("{prefix}{n}")).collect())
}

fn range(lo: u32, hi: u32) -> Option<std::ops::RangeInclusive<u32>> {
    (hi.checked_sub(lo)? < MAX_IDS as u32).then_some(lo..=hi)
}

fn choices(group: &str) -> Option<Vec<String>> {
    if let Some((a, b)) = group.split_once("..") {
        return Some(
            range(a.parse().ok()?, b.parse().ok()?)?
                .map(|n| n.to_string())
                .collect(),
        );
    }
    if !group.contains(',') || group.split(',').any(|p| p.trim().is_empty()) {
        return None;
    }
    Some(group.split(',').map(|p| p.trim().to_owned()).collect())
}

fn product(mut raw: &str) -> Option<Vec<String>> {
    let mut result = vec![String::new()];
    while let Some((prefix, tail)) = raw.split_once('{') {
        let (group, rest) = tail.split_once('}')?;
        let terms = choices(group)?;
        if result.len().checked_mul(terms.len())? > MAX_IDS {
            return None;
        }
        let mut next = Vec::new();
        for head in &result {
            for term in &terms {
                next.push(format!("{head}{prefix}{term}"));
            }
        }
        result = next;
        raw = rest;
    }
    for name in &mut result {
        name.push_str(raw);
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_ranges_and_cartesian_products() {
        assert_eq!(
            expand("part_{a,b}_t{0..1}").unwrap(),
            [
                "base:part_a_t0",
                "base:part_a_t1",
                "base:part_b_t0",
                "base:part_b_t1"
            ]
        );
        assert_eq!(
            expand("base:x、base:y_t1 至 base:y_t3").unwrap(),
            ["base:x", "base:y_t1", "base:y_t2", "base:y_t3"]
        );
        assert_eq!(
            expand("`base:x_t5` … `_t7`（3 项）").unwrap(),
            ["base:x_t5", "base:x_t6", "base:x_t7"]
        );
    }

    #[test]
    fn malformed_or_contextual_inputs_have_no_partial_result() {
        for input in [
            "",
            "base:x_t5 … _t7（2 项）",
            "base:x_t5 至 base:y_t7",
            "x_{1..0}",
            "x_{0..4294967295}",
            "a、b_{c,}",
            "p_{mat}",
            "z_<矿石>",
            "X",
            "a__b",
            "item:abc",
            "material:abc_2",
        ] {
            assert_eq!(expand(input), None, "{input}");
        }
    }
}
