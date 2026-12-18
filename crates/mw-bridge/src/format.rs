use serde::{Deserialize, Serialize};

pub(crate) const MARKER: &str = "[自动转发]";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum EventKind {
    PowerLost,
    PowerBack,
    StoreFull,
    Starved,
    OrderDone,
    OrderLate,
    RequestPosted,
    RequestClosed,
    Chat,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeEvent {
    pub at_ms: u64,
    pub base_name: String,
    pub kind: EventKind,
    pub amount: u64,
    /// 公开聊天的游戏名，调用方不可传入私聊。
    pub author: Option<String>,
    pub text: Option<String>,
}

// 去掉可能产生额外消息行或改变阅读方向的控制字符。
fn line(input: &str) -> String {
    input
        .chars()
        .map(|c| {
            if c.is_control() || matches!(c,'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}') {
                ' '
            } else {
                c
            }
        })
        .collect()
}

pub fn format_event(e: &BridgeEvent, utc_offset_min: i32) -> String {
    let amount = e.amount;
    let message = match e.kind {
        EventKind::PowerLost => "停电".into(),
        EventKind::PowerBack => "供电恢复".into(),
        EventKind::StoreFull => "存储已满".into(),
        EventKind::Starved => format!("{amount} 台机器缺料停机"),
        EventKind::OrderDone => format!("订单完成 ×{amount}"),
        EventKind::OrderLate => "订单将延迟".into(),
        EventKind::RequestPosted => format!("新需求 ×{amount}"),
        EventKind::RequestClosed => "需求已关闭".into(),
        EventKind::Chat => {
            let name = line(e.author.as_deref().unwrap_or_default());
            let raw = e.text.as_deref().unwrap_or_default();
            let mut end = raw.len().min(200);
            while !raw.is_char_boundary(end) {
                end -= 1;
            }
            return format!("{MARKER} {name}：{}", line(&raw[..end]));
        }
    };
    let min = ((e.at_ms / 60_000) as i64 + i64::from(utc_offset_min)).rem_euclid(1440);
    format!(
        "{MARKER} {}：{message}（{:02}:{:02}）",
        line(&e.base_name),
        min / 60,
        min % 60
    )
}
