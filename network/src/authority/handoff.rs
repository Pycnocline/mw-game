//! 交接日志的服务端写入侧：成功的操作先落日志，再提交各域，最后封存会话回执。
//!
//! 日志由 `mw-journal` 提供，载荷对它不透明。本模块约定记录里 `output` 的前 9 字节是
//! 账本标记（0 玩家命令、1 服务端斜杠命令）与请求摘要（小端），其后是回执字节；`Sealed` 只有这 9 字节。恢复时据此把结果
//! 放回会话账本，语义与回执账本一致：原操作号重试得到原结果，不再执行。
//!
//! 普通操作只追加，不等落盘；拾取、拆箱、箱包互转、遗物类交接写完调 `sync`。
//! 世界批次里的 `authority-journal` 域记录 `(实例号, next_seq, applied_upto)`，
//! 保存发生在模拟线程的安全边界，所以 `applied_upto` 取当时最后一条记录的序号。

use anyhow::{anyhow, bail, Context, Result};
use mw_journal::{DomainStage, Handoff, Journal, Kind, Record};
use mw_session::Digest;
use std::fs;
use std::path::Path;

/// 世界批次里的状态域名。
pub(super) const JOURNAL_DOMAIN: &str = "authority-journal";

/// 回执放在哪张账本里：玩家命令、服务端斜杠命令（独立账本），或网页控制台。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Ledger {
    Command = 0,
    Server = 1,
    /// 回执是 [`crate::web::WebReceipt`]，归网关保管，不进会话账本。
    Web = 2,
}

/// 一条成功操作的描述。
#[derive(Clone)]
pub(super) struct AppliedOp<'a> {
    pub(super) player: u64,
    pub(super) op: u64,
    pub(super) now_ms: u64,
    pub(super) ledger: Ledger,
    pub(super) digest: Digest,
    pub(super) handoff: Handoff,
    /// `(域名, 提交前修订)`。
    pub(super) pre: Vec<(String, u64)>,
    pub(super) domains: Vec<DomainStage>,
    /// 回执字节；世界提交才产生回执的操作留空，恢复时由重做得出。
    pub(super) receipt: &'a [u8],
}

/// 心跳间隔，单位游戏毫秒。
const BEAT_MS: u64 = 1000;

/// 服务端的交接日志。
pub(super) struct HandoffLog {
    /// 本次开服的首个序号；跨崩溃时区分回退的世界钟与前一次运行。
    pub(super) first_seq: u64,
    journal: Journal,
    /// 最近一条心跳的游戏毫秒；0 表示还没写过。
    last_beat: u64,
}

fn with_digest(ledger: Ledger, digest: Digest, receipt: &[u8]) -> Vec<u8> {
    let mut out = vec![ledger as u8];
    out.extend_from_slice(&digest.0.to_le_bytes());
    out.extend_from_slice(receipt);
    out
}

/// 拆出记录输出里的摘要与回执字节。
pub(super) fn split_output(output: &[u8]) -> Result<(Ledger, Digest, &[u8])> {
    let (head, rest) = output
        .split_at_checked(9)
        .ok_or_else(|| anyhow!("journal output too short"))?;
    let ledger = match head[0] {
        0 => Ledger::Command,
        1 => Ledger::Server,
        2 => Ledger::Web,
        other => bail!("unknown session ledger {other}"),
    };
    Ok((
        ledger,
        Digest(u64::from_le_bytes(head[1..].try_into()?)),
        rest,
    ))
}

/// 实例号放在日志目录里，首次创建时随机生成并落盘，之后沿用。
fn instance_id(dir: &Path) -> Result<u64> {
    let jdir = dir.join("journal");
    fs::create_dir_all(&jdir)?;
    let path = jdir.join("instance");
    if let Ok(bytes) = fs::read(&path) {
        let b: [u8; 8] = bytes
            .as_slice()
            .try_into()
            .context("journal instance file")?;
        return Ok(u64::from_le_bytes(b));
    }
    let mut b = [0u8; 8];
    aws_lc_rs::rand::fill(&mut b).map_err(|_| anyhow!("journal instance id unavailable"))?;
    let tmp = jdir.join("instance.tmp");
    fs::write(&tmp, b)?;
    // Windows 的 FlushFileBuffers 需要写权限，只读句柄会得到 Access is denied。
    fs::OpenOptions::new().write(true).open(&tmp)?.sync_all()?;
    fs::rename(&tmp, &path)?;
    Ok(u64::from_le_bytes(b))
}

impl HandoffLog {
    /// 打开（必要时创建）世界目录下的日志。中间损坏返回错误，由调用方拒绝启动并保留现场。
    pub(super) fn open(dir: &Path) -> Result<Self> {
        let instance = instance_id(dir)?;
        let journal = Journal::open(dir, instance).map_err(|e| anyhow!("journal open: {e}"))?;
        Ok(Self {
            first_seq: journal.next_seq(),
            journal,
            last_beat: 0,
        })
    }

    /// 把已追加的记录落盘；备份前调用。
    pub(super) fn sync(&mut self) -> Result<()> {
        self.journal
            .sync()
            .map_err(|e| anyhow!("journal sync: {e}"))
    }

    pub(super) fn journal(&self) -> &Journal {
        &self.journal
    }

    /// 追加一条成功记录并返回序号。`Durable` 类交接写完落盘。失败时调用方不得提交。
    pub(super) fn applied(&mut self, op: &AppliedOp<'_>) -> Result<u64> {
        let rec = Record {
            kind: Kind::Applied,
            seq: 0,
            player: op.player,
            op: op.op,
            now_ms: op.now_ms,
            handoff: op.handoff,
            pre: op.pre.clone(),
            domains: op.domains.clone(),
            output: with_digest(op.ledger, op.digest, op.receipt),
        };
        let seq = self.append(&rec)?;
        if op.handoff != Handoff::None {
            self.journal
                .sync()
                .map_err(|e| anyhow!("journal sync: {e}"))?;
        }
        Ok(seq)
    }

    /// 游戏时间每过 [`BEAT_MS`] 追加一条心跳，不落盘：崩溃丢掉最后几条只会让重放少推进几刻。
    pub(super) fn beat(&mut self, now_ms: u64) -> Result<()> {
        if now_ms < self.last_beat + BEAT_MS {
            return Ok(());
        }
        self.last_beat = now_ms;
        self.append(&Record {
            kind: Kind::Tick,
            seq: 0,
            player: 0,
            op: 0,
            now_ms,
            handoff: Handoff::None,
            pre: Vec::new(),
            domains: Vec::new(),
            output: Vec::new(),
        })?;
        Ok(())
    }

    /// 追加封存的“未执行”结论。
    pub(super) fn sealed(
        &mut self,
        player: u64,
        op: u64,
        now_ms: u64,
        digest: Digest,
    ) -> Result<u64> {
        self.append(&Record {
            kind: Kind::Sealed,
            seq: 0,
            player,
            op,
            now_ms,
            handoff: Handoff::None,
            pre: Vec::new(),
            domains: Vec::new(),
            output: with_digest(Ledger::Command, digest, &[]),
        })
    }

    /// 日志已写但提交失败时，标记该序号作废，恢复时跳过。
    pub(super) fn voided(&mut self, player: u64, op: u64, now_ms: u64, failed: u64) -> Result<u64> {
        self.append(&Record {
            kind: Kind::Fault,
            seq: 0,
            player,
            op,
            now_ms,
            handoff: Handoff::None,
            pre: Vec::new(),
            domains: Vec::new(),
            output: failed.to_le_bytes().to_vec(),
        })
    }

    fn append(&mut self, rec: &Record) -> Result<u64> {
        match self.journal.append(rec) {
            Ok(seq) => Ok(seq),
            Err(e) => bail!("journal append: {e}"),
        }
    }

    /// `authority-journal` 域的内容：`u64 实例号, u64 next_seq, u64 applied_upto`。
    pub(super) fn state_bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(24);
        for v in [
            self.journal.instance(),
            self.journal.next_seq(),
            self.journal.last_seq(),
        ] {
            out.extend_from_slice(&v.to_le_bytes());
        }
        out
    }
}

/// 读 `authority-journal` 域，返回 `(实例号, applied_upto)`。
pub(super) fn parse_state(bytes: &[u8]) -> Result<(u64, u64)> {
    if bytes.len() != 24 {
        bail!("authority-journal domain has {} bytes", bytes.len());
    }
    let n = |i: usize| u64::from_le_bytes(bytes[i * 8..i * 8 + 8].try_into().unwrap());
    Ok((n(0), n(2)))
}

/// 存档里交接日志域记录的“已应用到”序号；没有该域为 0。实例与日志目录不符则拒绝开服。
pub(super) fn applied_upto(
    store: &mut dyn mw_save::StateStore,
    handoff: &HandoffLog,
) -> anyhow::Result<u64> {
    Ok(match store.read_state(JOURNAL_DOMAIN)? {
        Some(bytes) => {
            let (instance, upto) = parse_state(&bytes)?;
            anyhow::ensure!(
                instance == handoff.journal().instance(),
                "authority-journal instance does not match the journal directory"
            );
            upto
        }
        None => 0,
    })
}
