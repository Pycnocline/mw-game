//! W2 告警计划。指标和时间由调用方提供，模块不访问时钟或网络。
#![forbid(unsafe_code)]
mod evaluate;
mod notify;
mod quiet;
mod save;

pub use evaluate::*;
pub use notify::*;
pub use quiet::*;
pub use save::DecodeError;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Info,
    Warn,
    Critical,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Key {
    pub rule: u32,
    pub base: u32,
    pub subject: u64,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertKind {
    Fired,
    Resolved,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Alert {
    pub key: Key,
    pub kind: AlertKind,
    pub at_ms: u64,
    pub value: i64,
    pub severity: Severity,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Notification {
    pub key: Key,
    pub at_ms: u64,
    pub count: u32,
    pub summary: bool,
    pub resolved: bool,
    pub severity: Severity,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PushPayload {
    pub title: String,
    pub body: String,
    pub url: String,
}

pub fn build_payload(
    base_name: &str,
    base: u32,
    kind_text: &str,
    count: u32,
    resolved: bool,
) -> PushPayload {
    let mut body = if resolved {
        format!("{kind_text} 已恢复")
    } else if count == 1 {
        kind_text.into()
    } else {
        format!("{kind_text} ×{count}")
    };
    let mut end = body.len().min(160);
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    body.truncate(end);
    PushPayload {
        title: base_name.into(),
        body,
        url: format!("/base/{base}"),
    }
}
