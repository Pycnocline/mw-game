//! 玩家脚本筛选：用 Luau 写一个 `accept(item)`，对物品表逐种判定一次，得到放行集合。
//!
//! 脚本在限量沙盒里运行：没有系统、文件、时间和随机数，内存、运行量和源码长度都有上限，
//! 超限或出错时整次判定失败，不给出部分结果。只有权威端运行脚本；模拟、回放和客户端
//! 只使用算好的集合，不依赖本包。物品属性沿用 [`mw_filter::ItemFacts`]。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod sandbox;

use mw_filter::ItemFacts;
use std::fmt;

/// 源代码字节上限。
pub const MAX_SOURCE: usize = 4096;
/// 判定一种物品最多的中断次数（循环回跳和函数调用）。
pub const ITEM_BUDGET: u64 = 100_000;
/// 一次判定整张物品表最多的中断次数。
pub const TOTAL_BUDGET: u64 = 10_000_000;
/// 脚本内存上限。
pub const MEMORY_LIMIT: usize = 8 << 20;

/// 脚本不能用的原因。行号从 1 起，取不到时为 `None`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ScriptError {
    /// 源代码超过 [`MAX_SOURCE`]。
    TooLong,
    /// 读不懂。
    Syntax {
        /// 出错行。
        line: Option<u32>,
        /// 解释器给出的原因。
        message: String,
    },
    /// 没有定义 `accept` 函数。
    NoAccept,
    /// 运行中出错。
    Runtime {
        /// 出错行。
        line: Option<u32>,
        /// 解释器给出的原因。
        message: String,
    },
    /// 运行量超限，多半是死循环。
    Budget,
    /// 内存超限。
    Memory,
}

impl fmt::Display for ScriptError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let at = |line: &Option<u32>| line.map_or_else(String::new, |n| format!("第 {n} 行："));
        match self {
            Self::TooLong => write!(f, "代码超过 {MAX_SOURCE} 字节"),
            Self::Syntax { line, message } => write!(f, "{}语法错误：{message}", at(line)),
            Self::NoAccept => write!(f, "需要定义 function accept(item)"),
            Self::Runtime { line, message } => write!(f, "{}{message}", at(line)),
            Self::Budget => write!(f, "运行量超限，检查是否有死循环"),
            Self::Memory => write!(f, "内存超限"),
        }
    }
}

impl std::error::Error for ScriptError {}

/// 对整张物品表运行 `source` 里的 `accept`，返回放行的编号，升序且不重复。
///
/// `items` 按调用方给出的顺序逐种判定。`accept` 返回 `false` 或 `nil` 表示拦下。
pub fn select<'a>(
    source: &str,
    items: impl Iterator<Item = (u32, ItemFacts<'a>)>,
) -> Result<Vec<u32>, ScriptError> {
    if source.len() > MAX_SOURCE {
        return Err(ScriptError::TooLong);
    }
    let script = sandbox::Script::load(source)?;
    let mut out = Vec::new();
    for (id, facts) in items {
        if script.accept(&facts)? {
            out.push(id);
        }
    }
    out.sort_unstable();
    out.dedup();
    Ok(out)
}
