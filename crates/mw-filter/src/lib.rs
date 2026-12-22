//! 规则卡片筛选：玩家用几张条件卡片描述“哪些物品放行”。
//!
//! 规则在设置时对物品表逐种判定一次，得到放行的物品编号集合，运行时只查集合。
//! 本包不依赖任何其他包：物品属性由调用方以 [`ItemFacts`] 给出。规则的文本编码见
//! [`Rule::encode`] 与 [`Rule::parse`]，存档、联机命令和窗口回显都用同一份文本。
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod codec;

pub use codec::{ParseError, MAX_CARDS, MAX_TEXT};

/// 管线规则原文以它开头时不是卡片规则，后面是一段玩家脚本，由宿主的脚本沙盒判定。
pub const SCRIPT_PREFIX: &str = "lua:";

/// 判定一种物品所需的属性。
#[derive(Clone, Copy, Debug)]
pub struct ItemFacts<'a> {
    /// 登记键，不带命名空间。
    pub key: &'a str,
    /// 显示名称。
    pub name: &'a str,
    /// 类别的小写英文名：`tool`、`device`、`block`、`material`、`other`。
    pub category: &'a str,
    /// 一组最多叠放的件数。
    pub stack: u32,
    /// 能否食用。
    pub food: bool,
    /// 是否挖掘工具。
    pub tool: bool,
}

/// 一张卡片上的条件。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cond {
    /// 就是这种物品（登记键）。
    Item(String),
    /// 名称包含这段文字。
    Name(String),
    /// 登记键包含这段文字。
    Key(String),
    /// 属于这个类别。
    Category(String),
    /// 最多叠放数小于这个值。
    StackBelow(u32),
    /// 能食用。
    Food,
    /// 是工具。
    Tool,
}

/// 一张卡片：条件，可取反。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    /// 取反。
    pub not: bool,
    /// 条件。
    pub cond: Cond,
}

/// 名单类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 只放行命中的。
    White,
    /// 拦下命中的，其余放行。
    Black,
}

/// 多张卡片的组合方式。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Join {
    /// 全部满足才算命中。
    All,
    /// 任一满足就算命中。
    Any,
}

/// 一套规则。没有卡片时什么都不命中：白名单全拦，黑名单全放。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rule {
    /// 名单类型。
    pub mode: Mode,
    /// 组合方式。
    pub join: Join,
    /// 卡片。
    pub cards: Vec<Card>,
}

impl Card {
    fn hit(&self, item: &ItemFacts) -> bool {
        let raw = match &self.cond {
            Cond::Item(key) => item.key == key,
            Cond::Name(part) => item.name.contains(part.as_str()),
            Cond::Key(part) => item.key.contains(part.as_str()),
            Cond::Category(c) => item.category == c,
            Cond::StackBelow(n) => item.stack < *n,
            Cond::Food => item.food,
            Cond::Tool => item.tool,
        };
        raw != self.not
    }
}

impl Rule {
    /// 这种物品是否放行。
    pub fn passes(&self, item: &ItemFacts) -> bool {
        let matched = !self.cards.is_empty()
            && match self.join {
                Join::All => self.cards.iter().all(|c| c.hit(item)),
                Join::Any => self.cards.iter().any(|c| c.hit(item)),
            };
        matched == (self.mode == Mode::White)
    }

    /// 对整张物品表判定一次，返回放行的编号，升序且不重复。
    pub fn select<'a>(&self, items: impl Iterator<Item = (u32, ItemFacts<'a>)>) -> Vec<u32> {
        let mut out: Vec<u32> = items
            .filter(|(_, facts)| self.passes(facts))
            .map(|(id, _)| id)
            .collect();
        out.sort_unstable();
        out.dedup();
        out
    }
}
