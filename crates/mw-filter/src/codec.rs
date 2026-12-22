//! 规则的文本编码：`<white|black>;<all|any>;卡片;卡片…`。
//!
//! 卡片是 `item=键`、`name=文字`、`key=文字`、`cat=类别`、`stack<数`、`food`、`tool`，
//! 前面加 `!` 表示取反。值里的 `%` 写成 `%25`，`;` 写成 `%3B`。

use crate::{Card, Cond, Join, Mode, Rule};

/// 一套规则最多几张卡片。
pub const MAX_CARDS: usize = 16;
/// 编码文本的最大字节数。
pub const MAX_TEXT: usize = 1024;

/// 规则文本读不懂。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// 超过 [`MAX_TEXT`] 或 [`MAX_CARDS`]。
    TooLong,
    /// 名单类型或组合方式不认识。
    BadHead,
    /// 某张卡片不认识，序号从 0 起。
    BadCard(usize),
}

fn escape(s: &str) -> String {
    s.replace('%', "%25").replace(';', "%3B")
}

fn unescape(s: &str) -> String {
    s.replace("%3B", ";").replace("%25", "%")
}

fn parse_card(text: &str) -> Option<Card> {
    let (not, body) = match text.strip_prefix('!') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let value = |prefix: &str| {
        body.strip_prefix(prefix)
            .filter(|v| !v.is_empty())
            .map(unescape)
    };
    let cond = match body {
        "food" => Cond::Food,
        "tool" => Cond::Tool,
        _ => {
            if let Some(v) = value("item=") {
                Cond::Item(v)
            } else if let Some(v) = value("name=") {
                Cond::Name(v)
            } else if let Some(v) = value("key=") {
                Cond::Key(v)
            } else if let Some(v) = value("cat=") {
                Cond::Category(v)
            } else {
                Cond::StackBelow(body.strip_prefix("stack<")?.parse().ok()?)
            }
        }
    };
    Some(Card { not, cond })
}

impl Rule {
    /// 编成一行文本。
    pub fn encode(&self) -> String {
        let mode = match self.mode {
            Mode::White => "white",
            Mode::Black => "black",
        };
        let join = match self.join {
            Join::All => "all",
            Join::Any => "any",
        };
        let mut out = format!("{mode};{join}");
        for card in &self.cards {
            out.push(';');
            if card.not {
                out.push('!');
            }
            out.push_str(&match &card.cond {
                Cond::Item(v) => format!("item={}", escape(v)),
                Cond::Name(v) => format!("name={}", escape(v)),
                Cond::Key(v) => format!("key={}", escape(v)),
                Cond::Category(v) => format!("cat={}", escape(v)),
                Cond::StackBelow(n) => format!("stack<{n}"),
                Cond::Food => "food".into(),
                Cond::Tool => "tool".into(),
            });
        }
        out
    }

    /// 读一行文本。任何一处读不懂都整条拒绝。
    pub fn parse(text: &str) -> Result<Rule, ParseError> {
        if text.len() > MAX_TEXT {
            return Err(ParseError::TooLong);
        }
        let mut parts = text.split(';');
        let mode = match parts.next() {
            Some("white") => Mode::White,
            Some("black") => Mode::Black,
            _ => return Err(ParseError::BadHead),
        };
        let join = match parts.next() {
            Some("all") => Join::All,
            Some("any") => Join::Any,
            _ => return Err(ParseError::BadHead),
        };
        let mut cards = Vec::new();
        for (i, part) in parts.enumerate() {
            if i >= MAX_CARDS {
                return Err(ParseError::TooLong);
            }
            cards.push(parse_card(part).ok_or(ParseError::BadCard(i))?);
        }
        Ok(Rule { mode, join, cards })
    }
}
