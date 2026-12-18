use mw_content::catalog::Row;
use std::{fs, path::Path};

pub(super) fn design(dir: &str) -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/design")
        .join(dir)
}

pub(super) struct Source {
    pub row: Row,
    pub name: String,
    pub role: String,
    pub origin: String,
}

fn section(heading: &str) -> String {
    let raw = heading.trim_start_matches('#').trim();
    let number = raw
        .split(|c: char| !c.is_ascii_digit() && c != '.')
        .next()
        .unwrap()
        .trim_end_matches('.');
    if number.is_empty() {
        raw.to_owned()
    } else {
        number.to_owned()
    }
}

fn columns(line: &str) -> Vec<&str> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(str::trim)
        .collect()
}

/// 只识别首列为 id 的表。普通索引、玩法循环和统计表不属于清单。
pub(super) fn sources(dir: &str) -> Vec<Source> {
    let mut paths = Vec::new();
    for item in fs::read_dir(design(dir)).unwrap() {
        let path = item.unwrap().path();
        let name = path.file_name().unwrap().to_str().unwrap();
        if name.starts_with("content") && name.ends_with(".md") {
            paths.push(path);
        }
    }
    paths.sort_by_key(|p| p.file_stem().unwrap().to_owned());
    let mut out = Vec::new();
    for path in paths {
        let file = path.file_stem().unwrap().to_str().unwrap();
        let text = fs::read_to_string(&path).unwrap();
        let mut lines = text.lines().map(str::trim).peekable();
        let mut current = String::new();
        while let Some(line) = lines.next() {
            if line.starts_with('#') {
                current = section(line);
            }
            if !line.starts_with('|')
                || !columns(line)[0].trim_matches('`').starts_with("id")
                || !lines
                    .peek()
                    .is_some_and(|l| l.starts_with('|') && l.contains("---"))
            {
                continue;
            }
            lines.next();
            while let Some(line) = lines.next_if(|l| l.starts_with('|')) {
                let cols = columns(line);
                let (tier, role, origin) = match cols.as_slice() {
                    [_, _, tier, role, origin] => (*tier, *role, *origin),
                    [_, group, usage] => ("—", *usage, *group),
                    _ => panic!("{file}: {line}"),
                };
                out.push(Source {
                    row: Row {
                        file: file.into(),
                        section: current.clone(),
                        listed_as: cols[0].replace('`', ""),
                        tier: tier.into(),
                    },
                    name: cols[1].to_owned(),
                    role: role.to_owned(),
                    origin: origin.replace('`', ""),
                });
            }
        }
    }
    out
}

pub fn rows_of(dir_name: &str) -> Vec<Row> {
    sources(dir_name).into_iter().map(|s| s.row).collect()
}
