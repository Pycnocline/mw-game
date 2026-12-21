//! 网页指令写进交接日志的回执：重启重放时据此让网关记住“这条已经做过”。
//!
//! 账户取记录里的玩家编号；这里只存设备号、设备内操作号、指令内容摘要和给网页的结果。

use serde_json::Value;

/// 一条已执行的网页指令。
#[derive(Clone, Debug, PartialEq)]
pub struct WebReceipt {
    /// 设备号。
    pub device: u32,
    /// 设备内操作号。
    pub op: u64,
    /// 指令内容摘要（`mw_console_gateway::fingerprint`）。
    pub hash: u64,
    /// 当时回给网页的结果。
    pub result: Value,
}

impl WebReceipt {
    /// 日志里的字节：`u32 设备, u64 操作号, u64 摘要, 结果 JSON`，整数小端。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.device.to_le_bytes().to_vec();
        out.extend_from_slice(&self.op.to_le_bytes());
        out.extend_from_slice(&self.hash.to_le_bytes());
        out.extend_from_slice(self.result.to_string().as_bytes());
        out
    }

    /// [`encode`](Self::encode) 的逆；字节不对返回 `None`。
    pub fn decode(bytes: &[u8]) -> Option<Self> {
        let (head, json) = bytes.split_at_checked(20)?;
        Some(Self {
            device: u32::from_le_bytes(head[..4].try_into().ok()?),
            op: u64::from_le_bytes(head[4..12].try_into().ok()?),
            hash: u64::from_le_bytes(head[12..].try_into().ok()?),
            result: serde_json::from_slice(json).ok()?,
        })
    }
}
