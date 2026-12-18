//! 每个团队通道各持有一个 Outbox。网关在入口过滤私聊并检查查询者对基地的权限。
#![forbid(unsafe_code)]
mod format;
mod outbox;

pub use format::*;
pub use outbox::*;

pub struct Backoff;
impl Backoff {
    pub const MAX_ATTEMPTS: u32 = 5;
    pub fn delay_ms(attempt: u32) -> Option<u64> {
        (1..=Self::MAX_ATTEMPTS)
            .contains(&attempt)
            .then(|| 3_000u64 << (attempt - 1))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Query {
    BaseStatus { base: String },
    Stock { item: String, base: String },
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Parsed {
    Query(Query),
    NotCommand,
    WriteRefused,
    Malformed,
}

/// 只解析单行查询；返回值不代表用户已获授权。
pub fn parse_inbound(text: &str) -> Parsed {
    if !text.starts_with('!') {
        return Parsed::NotCommand;
    }
    if text.len() > 200 || text.contains(['\r', '\n', '\u{0085}', '\u{2028}', '\u{2029}']) {
        return Parsed::Malformed;
    }
    if ["!下单", "!关机", "!开机", "!设置"]
        .iter()
        .any(|p| text.starts_with(p))
    {
        return Parsed::WriteRefused;
    }
    let mut parts = text.split_whitespace();
    match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some("!基地"), Some(base), None, None) => {
            Parsed::Query(Query::BaseStatus { base: base.into() })
        }
        (Some("!库存"), Some(item), Some(base), None) => Parsed::Query(Query::Stock {
            item: item.into(),
            base: base.into(),
        }),
        _ => Parsed::Malformed,
    }
}
