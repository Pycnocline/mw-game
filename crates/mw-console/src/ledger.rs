//! 服务器幂等键为账户和操作编号。每次操作的内容摘要由接线层提供。
use crate::{codec, DecodeError};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const RETENTION_MS: u64 = 604800000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LedgerCheck {
    New,
    Replay(Vec<u8>),
    Conflict,
    Expired,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    hash: u64,
    result: Vec<u8>,
    committed_ms: u64,
}

/// 服务器以 `(account, op)` 识别一次操作。接线层在查询和提交前，将
/// `(账户, 设备, 设备内操作号)` 映射为账户内唯一、单调递增的操作号。
/// 两台设备各自的第一条操作应分配不同编号。映射须和回执一起持久化，
/// 重试或读档后复用原编号，过期的操作不能重新分配编号。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Ledger {
    records: BTreeMap<(u64, u64), Record>,
    expired_through: BTreeMap<u64, u64>,
}

impl Ledger {
    pub fn new() -> Self {
        Self::default()
    }

    fn expired(&self, account: u64, op: u64) -> bool {
        self.expired_through
            .get(&account)
            .is_some_and(|&id| op <= id)
    }

    pub fn check(&self, account: u64, op: u64, content_hash: u64) -> LedgerCheck {
        match self.records.get(&(account, op)) {
            Some(row) if row.hash == content_hash => LedgerCheck::Replay(row.result.clone()),
            Some(_) => LedgerCheck::Conflict,
            None if self.expired(account, op) => LedgerCheck::Expired,
            None => LedgerCheck::New,
        }
    }

    /// 首次提交的回执与时间不可覆盖，重试不续期。
    pub fn commit(
        &mut self,
        account: u64,
        op: u64,
        content_hash: u64,
        result: Vec<u8>,
        now_ms: u64,
    ) {
        if !self.expired(account, op) {
            self.records.entry((account, op)).or_insert(Record {
                hash: content_hash,
                result,
                committed_ms: now_ms,
            });
        }
    }

    pub fn prune(&mut self, now_ms: u64) {
        self.records.retain(|&(account, op), record| {
            if now_ms.saturating_sub(record.committed_ms) < RETENTION_MS {
                return true;
            }
            let high = self.expired_through.entry(account).or_insert(op);
            *high = (*high).max(op);
            false
        });
    }

    pub fn encode(&self) -> Vec<u8> {
        codec::encode(
            2,
            &(
                self.records.iter().collect::<Vec<_>>(),
                self.expired_through.iter().collect::<Vec<_>>(),
            ),
        )
    }
    pub fn decode(b: &[u8]) -> Result<Self, DecodeError> {
        let (records, expired) = codec::decode(2, b)?;
        Ok(Self {
            records: codec::sorted(records)?,
            expired_through: codec::sorted(expired)?,
        })
    }
}
