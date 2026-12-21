use crate::{names, RegionTable};
use mw_worldgen::{ores::MAX_RADIUS, outcrop::MAX_OUTCROP_COLUMNS};
use std::collections::{BTreeMap, BTreeSet};

/// 允许分别装入单区表；跨区的矿根与特产冲突在组合时再检查。
pub fn validate_tables(all: &[RegionTable]) -> Vec<String> {
    let mut out = vec![];
    let mut regions = BTreeSet::new();
    let mut roots = BTreeMap::new();
    let mut specialties = BTreeSet::new();
    for t in all {
        let name = t.name();
        if !regions.insert(&t.region) {
            out.push(format!("{name}重复登记"));
        }
        validate_region(t, &mut out);
        for root in t
            .kinds
            .iter()
            .map(|k| k.root)
            .chain(t.reserved_roots.iter().copied())
        {
            if (t.region == "home" && root > 4) || (t.region != "home" && !(5..=11).contains(&root))
            {
                out.push(format!("{name}矿根编号 {root} 超出范围"));
            }
            if let Some(prev) = roots.insert(root, name) {
                if prev != name {
                    out.push(format!("{name}与{prev}重复使用矿根 {root}"));
                }
            }
        }
        for item in &t.specialty {
            if !specialties.insert(item) {
                continue;
            }
            // 矿团的选矿配方不构成另一处有根矿床。
            let places: Vec<_> = all
                .iter()
                .filter(|other| {
                    other.specialty.contains(item)
                        || other
                            .kinds
                            .iter()
                            .flat_map(|k| k.parts())
                            .any(|p| p.0 == *item)
                        || other.scatter.as_ref().is_some_and(|s| s.trace == *item)
                })
                .map(RegionTable::name)
                .collect();
            if places.len() > 1 {
                out.push(format!(
                    "特产 {item} 出现在多个区域（{}）",
                    places.join("、")
                ));
            }
        }
    }
    out
}

fn validate_region(t: &RegionTable, out: &mut Vec<String>) {
    let name = t.name();
    let level = match t.region.as_str() {
        "home" => Some(0),
        "near" => Some(1),
        "far" => Some(2),
        "deep" => Some(3),
        "reef" | "belt" => None,
        _ => {
            out.push(format!("未知区域 {name}"));
            return;
        }
    };
    if t.pass_level != level {
        out.push(format!("{name}通行等级不匹配"));
    }
    let empty = level.is_none();
    if empty && (!t.kinds.is_empty() || t.scatter.is_some() || !t.fluids.weights.is_empty()) {
        out.push(format!("{name}不得设置地面矿床、零散矿点或地下流体田"));
    }
    if !empty && t.kinds.iter().all(|k| k.weight == 0) {
        out.push(format!("{name}矿床权重总和为 0"));
    }
    if matches!(level, Some(1..=3)) {
        if t.specialty.is_empty() {
            out.push(format!("{name}没有特产"));
        }
        for item in &t.specialty {
            if !t
                .kinds
                .iter()
                .any(|k| k.weight > 0 && k.parts().any(|p| p.0 == *item && p.1 > 0))
            {
                out.push(format!("{name}特产 {item} 未出现在可生成的矿床中"));
            }
        }
        if !t.kinds.iter().any(|k| {
            k.weight > 0
                && k.parts()
                    .any(|p| p.1 > 0 && matches!(p.0.as_str(), "ore_iron" | "ore_copper"))
        }) {
            out.push(format!("{name}没有含铁类或铜类通用金属的矿床"));
        }
    }
    let mut ids = BTreeSet::new();
    for k in &t.kinds {
        if k.id.is_empty()
            || !ids.insert(&k.id)
            || k.y.0 <= 0
            || k.y.1 < k.y.0
            || !(1..=MAX_RADIUS).contains(&k.radius)
            || k.parts().any(|(id, w)| id.is_empty() || *w == 0)
        {
            out.push(format!("{name}矿床 {} 的编号、层位、半径或成分无效", k.id));
        }
        let max = MAX_OUTCROP_COLUMNS as u32;
        let named = k.outcrop.as_deref().is_none_or(|n| {
            n.strip_prefix("outcrop_").is_some_and(|r| {
                !r.is_empty()
                    && r.bytes()
                        .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
            })
        });
        if !named || k.outcrop_count.is_some_and(|n| !(1..=max).contains(&n)) {
            out.push(format!("{name}矿床 {} 的露头方块名或列数无效", k.id));
        }
    }
    let b = &t.bands;
    if b.deep.1 >= b.mid.0
        || b.mid.1 >= b.shallow.0
        || [b.shallow, b.mid, b.deep]
            .iter()
            .any(|&(lo, hi)| lo <= 0 || lo > hi)
    {
        out.push(format!("{name}深度带为空或相互重叠"));
    }
    if let Some(sc) = &t.scatter {
        let c = &sc.counts;
        for (n, (lo, hi)) in [(c.deep, b.deep), (c.mid, b.mid), (c.shallow, b.shallow)] {
            if sc.trace.is_empty() || i128::from(n) > (i128::from(hi) - i128::from(lo) + 1) * 256 {
                out.push(format!("{name}零散矿配置无效"));
            }
        }
    }
    let mut fluids = BTreeSet::new();
    if !empty && t.fluids.weights.iter().all(|f| f.1 == 0) {
        out.push(format!("{name}流体权重总和为 0"));
    }
    for (id, _) in &t.fluids.weights {
        let key = names::canonical(id);
        if names::rate(key).is_none() || !fluids.insert(key) {
            out.push(format!("{name}流体 {id} 未知或重复登记"));
        }
    }
    let expected = if t.region == "belt" { 4 } else { 0 };
    if t.clumps.len() != expected
        || t.clumps.iter().enumerate().any(|(i, c)| {
            c.name != ["A", "B", "C", "D"][i]
                || c.weight == 0
                || c.range.0 == 0
                || c.range.0 > c.range.1
                || c.range.1 > 100
                || c.comp.is_empty()
                || c.comp.iter().any(|p| p.0.is_empty() || p.1 == 0)
        })
    {
        out.push(format!("{name}矿团类型、距离、成分或权重无效"));
    }
}
