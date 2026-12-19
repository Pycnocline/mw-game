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

const CODEC_SENTINEL: u32 = u32::MAX;
const CODEC_VERSION: u32 = 2;
/// 单个玩家保留的最近幂等回执数量上限。
pub(crate) const MAX_RECEIPTS_PER_PLAYER: usize = 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
struct Entry {
    target: String,
    payload: Vec<u8>,
    expected_revision: Option<u64>,
    receipt: Receipt,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct CommandLog {
    entries: BTreeMap<(u64, u64), Entry>,
    retired: BTreeMap<u64, u64>,
}

pub(crate) enum Lookup {
    Hit(Receipt),
    Conflict,
    Retired,
    Miss,
}

impl CommandLog {
    pub fn lookup(&self, cmd: &RawCmd) -> Lookup {
        if self
            .retired
            .get(&cmd.player)
            .is_some_and(|&floor| cmd.op <= floor)
        {
            return Lookup::Retired;
        }
        let Some(entry) = self.entries.get(&(cmd.player, cmd.op)) else {
            return Lookup::Miss;
        };
        let rev_matches = entry
            .expected_revision
            .is_none_or(|exp| exp == cmd.expected_revision);
        if entry.target == cmd.target && entry.payload == cmd.payload && rev_matches {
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
                expected_revision: Some(cmd.expected_revision),
                receipt,
            },
        );
        let player = cmd.player;
        while self.entries.range((player, 0)..=(player, u64::MAX)).count() > MAX_RECEIPTS_PER_PLAYER
        {
            let oldest = *self
                .entries
                .range((player, 0)..=(player, u64::MAX))
                .next()
                .expect("已超过每玩家回执上限")
                .0;
            self.entries.remove(&oldest);
            self.retired
                .entry(player)
                .and_modify(|floor| *floor = (*floor).max(oldest.1))
                .or_insert(oldest.1);
        }
    }

    pub fn encode(&self, w: &mut Writer) {
        w.u32(CODEC_SENTINEL).u32(CODEC_VERSION);
        w.u32(self.retired.len() as u32);
        for (&player, &floor) in &self.retired {
            w.u64(player).u64(floor);
        }
        w.u32(self.entries.len() as u32);
        for (&(player, op), entry) in &self.entries {
            w.u64(player)
                .u64(op)
                .str(&entry.target)
                .bytes(&entry.payload)
                .u64(entry.receipt.revision)
                .bytes(&entry.receipt.output);
            match entry.expected_revision {
                Some(exp) => w.u8(1).u64(exp),
                None => w.u8(0).u64(0),
            };
        }
    }

    pub fn decode(r: &mut Reader<'_>) -> Result<Self, String> {
        let first = r.u32()?;
        let (is_v2, retired, count) = if first == CODEC_SENTINEL {
            let version = r.u32()?;
            if version != CODEC_VERSION {
                return Err(format!("不支持的命令回执账本版本 {version}"));
            }
            let retired_count = r.u32()? as usize;
            let mut retired = BTreeMap::new();
            for _ in 0..retired_count {
                let player = r.u64()?;
                let floor = r.u64()?;
                if retired.insert(player, floor).is_some() {
                    return Err("命令回执退役表存在重复键".into());
                }
            }
            let count = r.u32()? as usize;
            (true, retired, count)
        } else {
            (false, BTreeMap::new(), first as usize)
        };
        let mut entries = BTreeMap::new();
        for _ in 0..count {
            let player = r.u64()?;
            let op = r.u64()?;
            let target = r.str()?.to_owned();
            let payload = r.bytes()?.to_vec();
            let revision = r.u64()?;
            let output = r.bytes()?.to_vec();
            let expected_revision = if is_v2 {
                let has_exp = r.u8()?;
                let exp = r.u64()?;
                match has_exp {
                    0 => None,
                    1 => Some(exp),
                    _ => return Err("命令回执修订标记非法".into()),
                }
            } else {
                None
            };
            if entries
                .insert(
                    (player, op),
                    Entry {
                        target,
                        payload,
                        expected_revision,
                        receipt: Receipt { revision, output },
                    },
                )
                .is_some()
            {
                return Err("命令回执账本存在重复键".into());
            }
        }
        Ok(Self { entries, retired })
    }
}
