//! 把程序写成句式语言。

use crate::sentence::CATEGORIES;
use crate::{Move, Names, Program, Stmt, Test};
use mw_filter::{Cond, Join, Mode, Rule};

/// 语句里有特殊含义的词，物品名撞上时要加引号。
const KEYWORDS: [&str; 17] = [
    "非",
    "名称含",
    "代号含",
    "类别",
    "叠放少于",
    "能吃",
    "是工具",
    "且",
    "或",
    "少于",
    "至少",
    "每次",
    "留",
    "补到",
    "只要",
    "不要",
    "里",
];

pub(crate) fn quote(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""))
}

/// 能裸写就裸写。
fn word(s: &str) -> String {
    let special = |c: char| c.is_whitespace() || "\"'(){}=<>,，、#\\".contains(c);
    if s.is_empty() || s.chars().any(special) || KEYWORDS.contains(&s) {
        quote(s)
    } else {
        s.to_owned()
    }
}

fn list(labels: &[String]) -> String {
    labels
        .iter()
        .map(|l| word(l))
        .collect::<Vec<_>>()
        .join(", ")
}

fn cards(rule: &Rule, names: &dyn Names) -> String {
    let each = rule.cards.iter().map(|card| {
        let cond = match &card.cond {
            Cond::Item(key) => word(names.name(key).unwrap_or(key)),
            Cond::Name(v) => format!("名称含 {}", quote(v)),
            Cond::Key(v) => format!("代号含 {}", quote(v)),
            Cond::Category(id) => {
                let found = CATEGORIES.iter().find(|c| c.1 == id);
                format!("类别 {}", found.map_or(id.as_str(), |c| c.0))
            }
            Cond::StackBelow(n) => format!("叠放少于 {n}"),
            Cond::Food => "能吃".to_owned(),
            Cond::Tool => "是工具".to_owned(),
        };
        if card.not {
            format!("非 {cond}")
        } else {
            cond
        }
    });
    let join = match rule.join {
        Join::All => " 且 ",
        Join::Any => " 或 ",
    };
    each.collect::<Vec<_>>().join(join)
}

fn moving(m: &Move, names: &dyn Names) -> String {
    let mut out = format!("从 {} 到 {}", list(&m.from), list(&m.to));
    if let Some(rule) = &m.filter {
        let head = match rule.mode {
            Mode::White => "只要",
            Mode::Black => "不要",
        };
        out.push_str(&format!(" {head} {}", cards(rule, names)));
    }
    for (name, value) in [("每次", m.batch), ("留", m.keep), ("补到", m.upto)] {
        if let Some(v) = value {
            out.push_str(&format!(" {name} {v}"));
        }
    }
    out
}

fn body(stmts: &[Stmt], depth: usize, names: &dyn Names, out: &mut String) {
    let pad = "  ".repeat(depth);
    for stmt in stmts {
        match stmt {
            Stmt::Move(m) => out.push_str(&format!("{pad}{}\n", moving(m, names))),
            Stmt::If(i) => {
                let head = match i.filter.mode {
                    Mode::White => "",
                    Mode::Black => "不要 ",
                };
                let test = match i.test {
                    Test::Less => "少于",
                    Test::AtLeast => "至少",
                };
                out.push_str(&format!(
                    "{pad}如果 {} 里 {head}{} {test} {}\n",
                    list(&i.labels),
                    cards(&i.filter, names),
                    i.n
                ));
                body(&i.then, depth + 1, names, out);
                if !i.other.is_empty() {
                    out.push_str(&format!("{pad}否则\n"));
                    body(&i.other, depth + 1, names, out);
                }
                out.push_str(&format!("{pad}结束\n"));
            }
        }
    }
}

/// 写成句式语言，缩进两格。
pub fn print_sentence(program: &Program, names: &dyn Names) -> String {
    let mut out = String::new();
    for t in &program.triggers {
        out.push_str(&format!("每 {} 秒\n", t.every));
        body(&t.body, 1, names, &mut out);
        out.push_str("结束\n");
    }
    out
}
