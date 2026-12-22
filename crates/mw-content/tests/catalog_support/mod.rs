//! 八类清单共用的交接验收。设计表是独立输入，不从登记结果反推期望。
mod ids;
mod rows;

use mw_content::catalog::{check, load_dir, parse, CatalogFile, Entry, Phase};
pub use rows::rows_of;
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
};

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Counts {
    pub rows: usize,
    pub first: usize,
    pub later: usize,
    pub skip: usize,
    pub refs: usize,
    pub entries: usize,
}

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const CATALOGS: [&str; 8] = [
    "industry",
    "power",
    "logistics",
    "world",
    "bio",
    "magic",
    "endgame",
    "tools",
];

pub fn files(catalog: &str) -> Vec<CatalogFile> {
    load_dir(&Path::new(ROOT).join("data/catalog"), catalog).unwrap()
}

pub fn existing_ids() -> BTreeSet<String> {
    let blocks =
        fs::read_to_string(Path::new(ROOT).join("../../assets/packs/default/blocks.json")).unwrap();
    let data: serde_json::Value = serde_json::from_str(&blocks).unwrap();
    let (items, _) = mw_content::default_items().unwrap();
    data["blocks"]
        .as_object()
        .unwrap()
        .keys()
        .cloned()
        .chain(items.ids().map(|id| format!("base:{}", items.get(id).key)))
        // 分片里与旧表重复的键登记为别名，仍算已存在。
        .chain(
            mw_content::shard_alias::SHARD_ALIASES
                .iter()
                .map(|(alias, _)| format!("base:{alias}")),
        )
        .collect()
}

fn assert_global() {
    let all: Vec<_> = CATALOGS.iter().flat_map(|&name| files(name)).collect();
    let existing = existing_ids();
    let issues = check(&all, &|id| existing.contains(id));
    assert!(issues.is_empty(), "{issues:#?}");
    let loaded: BTreeSet<_> = all.iter().map(|f| f.catalog.as_str()).collect();
    let mut missing = BTreeSet::new();
    for e in all.iter().flat_map(|f| &f.entries) {
        for owner in e.ids.iter().filter_map(|id| e.owner_for(id)) {
            assert!(CATALOGS.contains(&owner), "未知登记方 {owner}");
            if !loaded.contains(owner) {
                missing.insert(owner);
            }
        }
    }
    for owner in missing {
        eprintln!("未检查 {owner} 的引用，登记文件尚未合入");
    }
}

/// 按文件和原文统计出现次数。聚合数字的附表也必须有唯一归宿。
pub fn covers(dir: &str, files: &[CatalogFile]) -> bool {
    let mut missing = BTreeSet::new();
    for row in rows_of(dir) {
        if !missing.insert((row.file, row.listed_as)) {
            return false;
        }
    }
    for e in files.iter().flat_map(|f| &f.entries) {
        for file in std::iter::once(&e.file).chain(&e.merged_from) {
            if !missing.remove(&(file.clone(), e.listed_as.clone())) {
                return false;
            }
        }
    }
    missing.is_empty()
}

fn compare_source(dir: &str, batches: &[CatalogFile]) {
    let rows = rows::sources(dir);
    let axes = ids::axes(dir, &rows);
    let index: BTreeMap<_, _> = rows
        .iter()
        .enumerate()
        .map(|(i, s)| ((&s.row.file, &s.row.listed_as), (i, s)))
        .collect();
    let mut last = BTreeMap::new();
    let mut section_batches: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for f in batches {
        let source_names: BTreeSet<_> = f.sources.iter().cloned().collect();
        let mut used = BTreeSet::new();
        for e in &f.entries {
            let key = &e.listed_as;
            for file in std::iter::once(&e.file).chain(&e.merged_from) {
                used.insert(format!("docs/design/{dir}/{file}.md"));
            }
            let (i, s) = index[&(&e.file, key)];
            assert!(
                last.insert(&e.file, i).is_none_or(|p| p < i),
                "次序不符 {key}"
            );
            let row = &s.row;
            assert_eq!(e.section, row.section, "{key}");
            section_batches
                .entry((&row.file, &row.section))
                .or_default()
                .insert(f.batch);
            assert_eq!(e.name, s.name, "{key}");
            assert_eq!(e.tier.as_deref().unwrap_or("—"), row.tier, "{key}");
            assert_eq!(e.role, s.role, "{key}");
            assert_eq!(e.origin, s.origin, "{key}");
            let mut expected = ids::expected(dir, row, &rows, &axes);
            let mut actual = e.ids.clone();
            expected.sort();
            actual.sort();
            assert_eq!(actual, expected, "{key}");
            if let Some((_, count)) = row.tier.split_once('×') {
                assert_eq!(
                    actual.len(),
                    count.trim_end_matches('）').parse::<usize>().unwrap(),
                    "{key}"
                );
            }
        }
        assert_eq!(source_names, used, "批次 {} 的来源", f.batch);
    }
    for ((file, section), batches) in section_batches {
        if batches.len() > 1 {
            let size = rows
                .iter()
                .filter(|s| &s.row.file == file && &s.row.section == section)
                .count();
            assert!(size > 100, "{file} §{section} 被拆分为 {batches:?}");
        }
    }
}

fn count(c: &mut Counts, e: &Entry) {
    c.entries += 1;
    c.rows += 1 + e.merged_from.len();
    let supplement = ["coverage", "extra", "added", "supplement", "additions"]
        .iter()
        .any(|s| e.file.contains(s))
        || ["查漏", "隐含", "补充", "核对", "补·", "待补设计"]
            .iter()
            .any(|s| e.origin.contains(s));
    assert!(
        !supplement || e.phase != Phase::First,
        "补充行误标首批 {}",
        e.listed_as
    );
    if e.owner.is_some() {
        c.refs += 1;
        return;
    }
    match e.phase {
        Phase::First => c.first += 1,
        Phase::Later => c.later += 1,
        Phase::Skip => c.skip += 1,
    }
}

pub fn assert_covered(catalog: &str, dir_name: &str, expect: Counts) {
    let batches = files(catalog);
    let mut counts = Counts::default();
    for (i, f) in batches.iter().enumerate() {
        assert_eq!(f.catalog, catalog);
        assert_eq!(f.batch, i as u32 + 1);
        assert!(!f.entries.is_empty());
        assert_eq!(&parse(&serde_json::to_string(f).unwrap()).unwrap(), f);
        for e in &f.entries {
            count(&mut counts, e);
        }
    }
    // 清单与设计表逐行互相核对；这里的条数只作下限，防两边一起误删。加条目不用改。
    let list = |c: &Counts| [c.rows, c.first, c.later, c.skip, c.refs, c.entries];
    assert!(
        list(&counts)
            .iter()
            .zip(list(&expect))
            .all(|(n, min)| *n >= min),
        "条目少了：{counts:?}，原有 {expect:?}"
    );
    assert!(covers(dir_name, &batches), "有遗漏或多余的清单行");
    compare_source(dir_name, &batches);
    assert_global();
}
