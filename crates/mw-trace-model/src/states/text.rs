//! 比对结果存成文本：每行一项，各栏用制表符隔开，能直接读，也能用普通工具比较。

use super::{First, Mark, Part, Report, Row};
use std::fmt::Write;

const HEAD: &str = "mw-states 1";

fn letter(m: Mark) -> char {
    match m {
        Mark::Still => '.',
        Mark::Moved => 'm',
        Mark::Differs => 'X',
    }
}

fn parse_mark(c: char) -> Option<Mark> {
    [Mark::Still, Mark::Moved, Mark::Differs]
        .into_iter()
        .find(|kind| letter(*kind) == c)
}

/// 名字里不能有分隔符。
fn clean(s: &str) -> String {
    s.replace(char::is_control, " ")
}

impl Report {
    /// 存成文本。
    pub fn encode(&self) -> String {
        let [a, b] = &self.runs;
        let mut out = format!(
            "{HEAD}\nworld\t{}\nruns\t{}\t{}\n",
            clean(&self.world),
            clean(a),
            clean(b)
        );
        for part in &self.parts {
            out += "part";
            for t in &part.times {
                let _ = write!(out, "\t{t}");
            }
            out.push('\n');
            for r in &part.rows {
                let marks: String = r.marks.iter().copied().map(letter).collect();
                let _ = write!(out, "row\t{}\t{marks}", clean(&r.name));
                if let Some(f) = r.first {
                    let size = |s: Option<usize>| s.map_or("-".to_owned(), |n| n.to_string());
                    let [x, y] = f.sizes.map(size);
                    let _ = write!(out, "\t{}\t{x}\t{y}\t{}", f.at, f.offset);
                }
                out.push('\n');
            }
        }
        out
    }

    /// 读回 [`encode`](Self::encode) 写出的文本。
    pub fn decode(text: &str) -> Result<Self, String> {
        let mut lines = text.lines().enumerate();
        if lines.next().map(|(_, l)| l) != Some(HEAD) {
            return Err("不是状态比对结果，或版本不同".into());
        }
        let mut report = Self::default();
        for (i, line) in lines {
            let fields: Vec<&str> = line.split('\t').collect();
            report
                .line(&fields)
                .ok_or_else(|| format!("第 {} 行读不懂", i + 1))?;
        }
        Ok(report)
    }

    fn line(&mut self, fields: &[&str]) -> Option<()> {
        match fields {
            ["world", name] => self.world = (*name).to_owned(),
            ["runs", a, b] => self.runs = [(*a).to_owned(), (*b).to_owned()],
            ["part", times @ ..] => self.parts.push(Part {
                times: times
                    .iter()
                    .map(|t| t.parse().ok())
                    .collect::<Option<_>>()?,
                rows: Vec::new(),
            }),
            ["row", name, marks, first @ ..] => {
                let part = self.parts.last_mut()?;
                let row = Row {
                    name: (*name).to_owned(),
                    marks: marks.chars().map(parse_mark).collect::<Option<_>>()?,
                    first: self::first(first)?,
                };
                let at = row.marks.iter().position(|m| *m == Mark::Differs);
                if row.marks.len() != part.times.len() || at != row.first.map(|f| f.at) {
                    return None;
                }
                part.rows.push(row);
            }
            _ => return None,
        }
        Some(())
    }
}

/// 外层 `None` 是读不懂，内层是没有不同。
fn first(fields: &[&str]) -> Option<Option<First>> {
    let size = |s: &str| match s {
        "-" => Some(None),
        n => n.parse().ok().map(Some),
    };
    match fields {
        [] => Some(None),
        [at, a, b, offset] => Some(Some(First {
            at: at.parse().ok()?,
            sizes: [size(a)?, size(b)?],
            offset: offset.parse().ok()?,
        })),
        _ => None,
    }
}
