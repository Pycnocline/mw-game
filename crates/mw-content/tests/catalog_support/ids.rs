use super::rows::{design, Source};
use mw_content::catalog::{expand, Row};
use std::collections::BTreeMap;

type Axes = BTreeMap<String, String>;

pub(super) fn axes(dir: &str, rows: &[Source]) -> Axes {
    let mut axes = Axes::new();
    if dir != "tools" {
        return axes;
    }
    let text = std::fs::read_to_string(design(dir).join("content.md")).unwrap();
    for line in text.lines().filter(|l| l.starts_with("| `")) {
        let cells: Vec<_> = line.trim_matches('|').split('|').map(str::trim).collect();
        if cells.len() != 3 {
            continue;
        }
        let (Some((key, _)), Ok(count)) = (cells[0].split_once('（'), cells[2].parse::<usize>())
        else {
            continue;
        };
        let values = cells[1].replace('`', "");
        assert_eq!(values.split('、').count(), count, "{line}");
        axes.insert(key.trim_matches('`').into(), values.replace('、', ","));
    }
    let extra = rows
        .iter()
        .filter(|r| {
            r.row.file == "content-extra-gear" && matches!(r.name.as_str(), "鹤嘴锄" | "重劈刀")
        })
        .map(|r| r.row.listed_as.strip_prefix("base:tool_").unwrap())
        .collect::<Vec<_>>();
    assert_eq!(extra.len(), 2);
    axes.insert("shape2".to_owned(), extra.join(","));
    axes
}

pub(super) fn expected(dir: &str, row: &Row, rows: &[Source], axes: &Axes) -> Vec<String> {
    let mut key = row.listed_as.clone();
    if dir == "industry-core" {
        return industry(row, rows);
    }
    for (axis, values) in axes {
        key = key.replace(&format!("{{{axis}}}"), &format!("{{{values}}}"));
    }
    expand(&key).unwrap_or_else(|| panic!("无法展开 {key}"))
}

fn industry(row: &Row, rows: &[Source]) -> Vec<String> {
    let key = &row.listed_as;
    match row.section.as_str() {
        "8.2" => return vec![format!("material:{key}")],
        "8.1" => return forms(key, rows),
        _ => (),
    }
    if key.contains("<结构>") {
        return rows
            .iter()
            .filter(|s| s.row.section == "2.1")
            .map(|s| {
                let (part, _) = s
                    .row
                    .listed_as
                    .strip_prefix("base:")
                    .unwrap()
                    .split_once("_controller_")
                    .unwrap();
                key.replace("<结构>", part)
            })
            .collect();
    }
    if key.contains("<矿石>") {
        return rows
            .iter()
            .filter(|s| s.row.section == "7" && s.name.ends_with("矿石"))
            .map(|s| key.replace("<矿石>", s.row.listed_as.strip_prefix("base:ore_").unwrap()))
            .collect();
    }
    let tier = row.tier.split('（').next().unwrap();
    if let Some((start, end)) = tier.split_once('–') {
        let prefix = start.trim_end_matches(|c: char| c.is_ascii_digit());
        let lo: u32 = start.strip_prefix(prefix).unwrap().parse().unwrap();
        let hi: u32 = end.strip_prefix(prefix).unwrap().parse().unwrap();
        let base = key.strip_suffix(&format!("_{start}")).unwrap_or(key);
        return std::iter::once(key.clone())
            .chain((lo + 1..=hi).map(|n| format!("{base}_{prefix}{n}")))
            .collect();
    }
    expand(key).unwrap()
}

fn forms(key: &str, rows: &[Source]) -> Vec<String> {
    let form = key
        .strip_prefix("base:")
        .unwrap()
        .strip_suffix("_<材料>")
        .unwrap();
    let mut out = Vec::new();
    for entry in rows.iter().filter(|s| s.row.section == "8.2") {
        let material = &entry.row.listed_as;
        let prefix = match entry.role.split('，').next().unwrap() {
            "金属" | "合金" => form,
            "晶体" => match form {
                "ingot" => "boule",
                "plate" => "slice",
                "powder" | "rod" => form,
                // 碎晶由 8.3 的独立条目登记，避免同一物品出现两次。
                "fines" if material != "silicon" => form,
                _ => continue,
            },
            "聚合物" if matches!(form, "powder" | "fines" | "plate" | "tube" | "molten") => form,
            "矿物" if matches!(form, "powder" | "fines") => form,
            "聚合物" | "矿物" => continue,
            unknown => panic!("未知材料类别 {unknown}"),
        };
        out.push(format!("base:{prefix}_{material}"));
    }
    out
}
