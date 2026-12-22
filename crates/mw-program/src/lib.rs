//! 工厂控制器的程序结构与三种写法的互转。
//!
//! [`Program`] 是唯一的中间表示：规则卡片界面直接编辑它；[`print_sentence`] 与
//! [`parse_sentence`] 读写句式语言；[`to_luau`] 生成固定写法的 Luau，[`from_luau`]
//! 只认这种写法，靠读语法判断，不运行脚本。本包不读世界，也不启动脚本虚拟机。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod check;
mod luau;
mod recognize;
mod sentence;
mod text;
mod token;

pub use check::validate;
pub use luau::to_luau;
pub use recognize::from_luau;
pub use sentence::parse_sentence;
pub use text::print_sentence;

use mw_filter::Rule;
use std::fmt;

/// 源文本字节上限。
pub const MAX_TEXT: usize = 4096;
/// 触发器个数上限。
pub const MAX_TRIGGERS: usize = 8;
/// 语句总数上限（含嵌套）。
pub const MAX_STATEMENTS: usize = 64;
/// 条件语句嵌套层数上限。
pub const MAX_DEPTH: usize = 4;
/// 一个名字的字符数上限。
pub const MAX_LABEL: usize = 24;

/// 一份控制器程序。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Program {
    /// 定时触发器，按书写顺序执行。
    pub triggers: Vec<Trigger>,
}

impl Program {
    /// 程序里提到的全部名字，含条件里数库存的。
    pub fn labels(&self) -> std::collections::BTreeSet<&str> {
        fn walk<'a>(body: &'a [Stmt], out: &mut std::collections::BTreeSet<&'a str>) {
            for stmt in body {
                match stmt {
                    Stmt::Move(m) => out.extend(m.from.iter().chain(&m.to).map(String::as_str)),
                    Stmt::If(i) => {
                        out.extend(i.labels.iter().map(String::as_str));
                        walk(&i.then, out);
                        walk(&i.other, out);
                    }
                }
            }
        }
        let mut out = std::collections::BTreeSet::new();
        for trigger in &self.triggers {
            walk(&trigger.body, &mut out);
        }
        out
    }
}

/// 每隔一段游戏时间执行一次。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Trigger {
    /// 间隔秒数，至少 1。
    pub every: u32,
    /// 依次执行的语句。
    pub body: Vec<Stmt>,
}

/// 一条语句。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Stmt {
    /// 搬运物品。
    Move(Move),
    /// 按库存判断。
    If(If),
}

/// 从一些名字指向的方块取物品，放进另一些。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Move {
    /// 来源名字。
    pub from: Vec<String>,
    /// 目标名字。
    pub to: Vec<String>,
    /// 只搬规则放行的物品；`None` 表示全部。
    pub filter: Option<Rule>,
    /// 每次最多搬几件。
    pub batch: Option<u32>,
    /// 来源里每种至少留几件。
    pub keep: Option<u32>,
    /// 目标里每种补到几件为止。
    pub upto: Option<u32>,
}

/// 库存条件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct If {
    /// 数哪些名字里的库存。
    pub labels: Vec<String>,
    /// 数哪些物品（件数相加）。
    pub filter: Rule,
    /// 比较方式。
    pub test: Test,
    /// 比较的件数。
    pub n: u32,
    /// 条件成立时执行。
    pub then: Vec<Stmt>,
    /// 不成立时执行。
    pub other: Vec<Stmt>,
}

/// 库存与件数的比较。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Test {
    /// 少于。
    Less,
    /// 大于等于。
    AtLeast,
}

/// 物品名字与登记键的对照，由调用方按物品表提供。句式语言里用名字指物品。
pub trait Names {
    /// 这个键对应的、能唯一指回它的名字。
    fn name(&self, key: &str) -> Option<&str>;
    /// 名字或键对应的登记键。
    fn key(&self, word: &str) -> Option<&str>;
}

/// 读不懂或超限。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    /// 出错行，从 1 起；0 表示整份程序。
    pub line: u32,
    /// 原因。
    pub message: String,
}

impl Error {
    pub(crate) fn new(line: u32, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.line {
            0 => f.write_str(&self.message),
            n => write!(f, "第 {n} 行：{}", self.message),
        }
    }
}

impl std::error::Error for Error {}

/// 解析结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    /// 读出的程序。
    pub program: Program,
    /// 源文本里有注释：转成别的写法会丢掉，界面要先提示。
    pub comments: bool,
}
