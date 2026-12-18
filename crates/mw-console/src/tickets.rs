//! 一次性确认。调用方生成未使用的票据值，并把指令目标与参数一起计入摘要。
use crate::{codec, ConsoleCommand, DecodeError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const TICKET_MS: u64 = 60000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Risk {
    Normal,
    Confirm,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RiskCtx {
    pub order_in_progress: bool,
    pub machines_affected: u32,
    pub target_triggers_orders: bool,
}

pub fn risk(cmd: &ConsoleCommand, ctx: &RiskCtx) -> Risk {
    use ConsoleCommand::*;
    match cmd {
        CancelOrder { .. } if ctx.order_in_progress => Risk::Confirm,
        SetMachineEnabled { enabled: false, .. } if ctx.machines_affected >= 20 => Risk::Confirm,
        SetTarget { .. } if ctx.target_triggers_orders => Risk::Confirm,
        _ => Risk::Normal,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TicketError {
    Unknown,
    Expired,
    Mismatch,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ticket {
    device: u32,
    cmd_hash: u64,
    issued_ms: u64,
    consumed: bool,
}

/// 每个账户单独持有一份票据表。设备编号仅在账户内唯一，接线层须按已认证
/// 的账户选取表，并在保存和恢复时保留账户与票据表的对应关系。
/// 定期调用 [Tickets::prune] 清理超过有效期的记录，包括已消费的记录。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tickets {
    records: BTreeMap<u64, Ticket>,
}

impl Tickets {
    pub fn new() -> Self {
        Self::default()
    }

    /// 原有效期内重放发放请求，不能改绑、续期或重新激活已消费的票据。
    /// 过期后可直接发放新票据，无需等下一次清理。
    pub fn issue(&mut self, ticket: u64, device: u32, cmd_hash: u64, now_ms: u64) {
        if self
            .records
            .get(&ticket)
            .is_some_and(|t| now_ms.saturating_sub(t.issued_ms) < TICKET_MS)
        {
            return;
        }
        self.records.insert(
            ticket,
            Ticket {
                device,
                cmd_hash,
                issued_ms: now_ms,
                consumed: false,
            },
        );
    }

    pub fn redeem(
        &mut self,
        ticket: u64,
        device: u32,
        cmd_hash: u64,
        now_ms: u64,
    ) -> Result<(), TicketError> {
        let t = self.records.get_mut(&ticket).ok_or(TicketError::Unknown)?;
        if t.consumed {
            return Err(TicketError::Unknown);
        }
        let age = now_ms
            .checked_sub(t.issued_ms)
            .ok_or(TicketError::Unknown)?;
        if age >= TICKET_MS {
            t.consumed = true;
            return Err(TicketError::Expired);
        }
        if t.device != device || t.cmd_hash != cmd_hash {
            return Err(TicketError::Mismatch);
        }
        t.consumed = true;
        Ok(())
    }
    pub fn prune(&mut self, now_ms: u64) {
        self.records
            .retain(|_, t| now_ms.saturating_sub(t.issued_ms) < TICKET_MS);
    }
    pub fn encode(&self) -> Vec<u8> {
        codec::encode(5, &self.records.iter().collect::<Vec<_>>())
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        Ok(Self {
            records: codec::sorted(codec::decode(5, b)?)?,
        })
    }
}
