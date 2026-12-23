//! 世界元数据：种子、方块名称表、出生点和生成器记录。纯文本，逐行 `键 值`。

use crate::error::SaveError;
use mw_world::NameTable;
use std::collections::BTreeMap;

/// 本程序写出的存档格式版本。坐标换成 64 位时各文件的字节格式一起变，升到 4（2、3 是多代布局的占位文件用掉的）。
pub const FORMAT_VERSION: u32 = if mw_coord::WIDE { 4 } else { 1 };
const MAGIC: &str = "mw-world-save";

/// 世界元数据：种子、方块名称表、出生点和调用方记录。`to_text` / `from_text` 读写纯文本格式。
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct WorldMeta {
    /// 世界种子。
    pub seed: i64,
    /// 存档时的方块编号到名称的表。
    pub names: NameTable,
    /// 出生点方块坐标。
    pub spawn: Option<[i64; 3]>,
    /// 调用方自定的记录，如保底点。值可含任意文字，包括换行。
    pub records: BTreeMap<String, String>,
}

fn escape(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
}

fn unescape(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some(o) => out.push(o),
            None => out.push('\\'),
        }
    }
    out
}

impl WorldMeta {
    /// 写成纯文本，首行为文件头（含 [`FORMAT_VERSION`]）。
    pub fn to_text(&self) -> String {
        let mut s = format!("{MAGIC} {FORMAT_VERSION}\nseed {}\n", self.seed);
        if let Some([x, y, z]) = self.spawn {
            s += &format!("spawn {x} {y} {z}\n");
        }
        for (k, v) in &self.records {
            s += &format!("record {} {}\n", escape(k).replace(' ', "\\ "), escape(v));
        }
        s += &format!("names {}\n", self.names.names().len());
        for n in self.names.names() {
            s += &format!("{}\n", escape(n));
        }
        s
    }

    /// 解析纯文本。文件头版本与 [`FORMAT_VERSION`] 不同返回 `SaveError::Version`；
    /// 版本为 0、文件头错误或缺少种子等格式问题返回 `SaveError::Corrupt`。
    pub fn from_text(text: &str) -> Result<Self, SaveError> {
        let bad = |what: &str| SaveError::Corrupt(format!("元数据：{what}"));
        let mut lines = text.lines();
        let head = lines.next().ok_or_else(|| bad("空文件"))?;
        let version: u32 = head
            .strip_prefix(MAGIC)
            .and_then(|s| s.strip_prefix(' '))
            .and_then(|v| v.parse().ok())
            .ok_or_else(|| bad("文件头不对"))?;
        if version == 0 {
            return Err(bad("版本无效"));
        }
        if version != FORMAT_VERSION {
            return Err(SaveError::Version(version));
        }
        let mut meta = WorldMeta::default();
        let mut seed = None;
        while let Some(line) = lines.next() {
            let (key, rest) = line.split_once(' ').unwrap_or((line, ""));
            match key {
                "seed" => seed = Some(rest.trim().parse().map_err(|_| bad("种子"))?),
                "spawn" => {
                    let v: Vec<i64> = rest
                        .split(' ')
                        .map(|t| t.parse::<i64>().map_err(|_| bad("出生点")))
                        .collect::<Result<_, _>>()?;
                    meta.spawn = Some(<[i64; 3]>::try_from(v).map_err(|_| bad("出生点"))?);
                }
                "record" => {
                    let (k, v) = split_record(rest);
                    meta.records.insert(unescape(&k), unescape(v));
                }
                "names" => {
                    let n: usize = rest.trim().parse().map_err(|_| bad("名称表长度"))?;
                    let names: Vec<String> = lines.by_ref().take(n).map(unescape).collect();
                    if names.len() != n {
                        return Err(bad("名称表不完整"));
                    }
                    meta.names = NameTable::from_names(names);
                }
                _ => {}
            }
        }
        meta.seed = seed.ok_or_else(|| bad("缺少种子"))?;
        Ok(meta)
    }
}

/// 记录的键里的空格写成 `\ `，第一个未转义的空格分开键和值。
fn split_record(rest: &str) -> (String, &str) {
    let mut key = String::new();
    let mut chars = rest.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '\\' => {
                key.push('\\');
                if let Some((_, n)) = chars.next() {
                    if n != ' ' {
                        key.push(n);
                    } else {
                        key.push(' ');
                    }
                }
            }
            ' ' => return (key, &rest[i + 1..]),
            _ => key.push(c),
        }
    }
    (key, "")
}
