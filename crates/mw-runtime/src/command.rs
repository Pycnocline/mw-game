//! 外部输入命令、幂等回执与修订校验。
//!
//! 同一 `(player, op)` 重复提交必须返回首次执行的回执，同号异内容拒绝；
//! 新请求必须匹配目标系统当前修订号。

use mw_save::{Reader, Writer};
use std::collections::BTreeMap;

/// 宿主提交给世界的一条外部命令。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawCmd {
    /// 发起玩家或调用方编号。
    pub player: u64,
    /// 该玩家的递增操作编号，用于幂等去重。
    pub op: u64,
    /// 期望的目标系统修订号，过期请求将被拒绝。
    pub expected_revision: u64,
    /// 目标系统名称。
    pub target: String,
    /// 不透明命令负载，由目标系统自行解码校验。
    pub payload: Vec<u8>,
}

/// 命令执行成功或幂等重放时返回的回执。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Receipt {
    /// 命令生效后目标系统的修订号。
    pub revision: u64,
    /// 系统返回的编码回执数据。
    pub output: Vec<u8>,
}

/// 命令被拒绝的原因。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CommandError {
    /// 找不到目标系统。
    UnknownTarget(String),
    /// 同一 `(player, op)` 携带了不同的目标或负载。
    Conflict,
    /// 目标系统当前修订号与预期不符。
    Stale {
        /// 请求期望的修订号。
        expected: u64,
        /// 目标系统当前的修订号。
        actual: u64,
    },
    /// 目标系统业务校验拒绝了该命令。
    Rejected(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    target: String,
    payload: Vec<u8>,
    receipt: Receipt,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CommandLog {
    entries: BTreeMap<(u64, u64), Entry>,
}

pub(crate) enum Lookup {
    Hit(Receipt),
    Conflict,
    Miss,
}

impl CommandLog {
    pub fn lookup(&self, cmd: &RawCmd) -> Lookup {
        let Some(entry) = self.entries.get(&(cmd.player, cmd.op)) else {
            return Lookup::Miss;
        };
        if entry.target == cmd.target && entry.payload == cmd.payload {
            Lookup::Hit(entry.receipt.clone())
        } else {
            Lookup::Conflict
        }
    }

    pub fn record(&mut self, cmd: &RawCmd, receipt: Receipt) {
        self.entries.insert(
            (cmd.player, cmd.op),
            Entry {
                target: cmd.target.clone(),
                payload: cmd.payload.clone(),
                receipt,
            },
        );
    }

    pub fn encode(&self, w: &mut Writer) {
        w.u32(self.entries.len() as u32);
        for (&(player, op), entry) in &self.entries {
            w.u64(player)
                .u64(op)
                .str(&entry.target)
                .bytes(&entry.payload)
                .u64(entry.receipt.revision)
                .bytes(&entry.receipt.output);
        }
    }

    pub fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let count = r.u32()? as usize;
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let player = r.u64()?;
            let op = r.u64()?;
            let target = r.str()?.to_owned();
            let payload = r.bytes()?.to_vec();
            let revision = r.u64()?;
            let output = r.bytes()?.to_vec();
            if entries
                .insert(
                    (player, op),
                    Entry {
                        target,
                        payload,
                        receipt: Receipt { revision, output },
                    },
                )
                .is_some()
            {
                return Err("命令回执账本存在重复键".into());
            }
        }
        Ok(Self { entries })
    }
}
