use crate::{
    versions::VersionLog, Admit, Digest, OpId, OpTable, PlayerId, ResumePlan, SessionError,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Connecting,
    SecureOk,
    Active,
    Suspended { since_ms: u64 },
    Closed,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Gate {
    Ok,
    NotReady(Phase),
}
#[derive(Debug, Clone, Copy)]
pub struct Config {
    pub window: usize,
    pub suspend_ms: u64,
    pub log_cap: usize,
}
impl Default for Config {
    fn default() -> Self {
        Self {
            window: 128,
            suspend_ms: 120_000,
            log_cap: 128,
        }
    }
}

struct Session {
    phase: Phase,
    token: u64,
}

pub struct Server {
    cfg: Config,
    sessions: BTreeMap<PlayerId, Session>,
    table: OpTable,
    log: VersionLog,
}

impl Server {
    pub fn new(cfg: Config) -> Self {
        Self {
            cfg,
            sessions: BTreeMap::new(),
            table: OpTable::new(cfg.window),
            log: VersionLog::new(cfg.log_cap),
        }
    }

    /// 接入共享回执账本。`rank` 小的服务先被淘汰。
    pub fn with_ledger(cfg: Config, ledger: Arc<crate::ReceiptLedger>, rank: u8) -> Self {
        Self {
            table: OpTable::with_ledger(cfg.window, ledger, rank),
            ..Self::new(cfg)
        }
    }

    /// 恢复到共享账本里，加载时同样按字节上限淘汰。
    pub fn restore_in(
        cfg: Config,
        bytes: &[u8],
        ledger: Arc<crate::ReceiptLedger>,
        rank: u8,
    ) -> Result<Self, SessionError> {
        Ok(Self {
            table: OpTable::from_bytes_in(bytes, cfg.window, ledger, rank)?,
            ..Self::new(cfg)
        })
    }

    /// Restores receipts only. Every connection must authenticate again.
    pub fn restore(cfg: Config, bytes: &[u8]) -> Result<Self, SessionError> {
        Ok(Self {
            table: OpTable::from_bytes(bytes, cfg.window)?,
            ..Self::new(cfg)
        })
    }

    pub fn operations(&self) -> &OpTable {
        &self.table
    }

    /// Crash replay: records the result of an operation whose effects were redone from a
    /// journal. Same semantics as `submit` + `commit` without a live connection; an operation
    /// the table already knows (committed, in flight or stale) is left as it is, so replaying
    /// twice is harmless.
    pub fn replay_commit(&mut self, p: PlayerId, op: OpId, d: Digest, result: Vec<u8>) {
        if matches!(self.table.admit(p, op, d), Admit::New) {
            let _ = self.table.commit(p, op, result);
        }
    }
    pub fn phase(&self, p: PlayerId) -> Phase {
        self.sessions.get(&p).map_or(Phase::Connecting, |s| s.phase)
    }
    pub fn secure_verified(&mut self, p: PlayerId) {
        if matches!(self.phase(p), Phase::Connecting | Phase::Closed) {
            self.sessions.insert(
                p,
                Session {
                    phase: Phase::SecureOk,
                    token: 0,
                },
            );
        }
    }
    pub fn authenticated(&mut self, p: PlayerId, token: u64) -> Result<(), SessionError> {
        let s = self.sessions.get_mut(&p).ok_or(SessionError::NotSecure)?;
        match s.phase {
            Phase::Active | Phase::Suspended { .. } => return Err(SessionError::AlreadyActive),
            Phase::SecureOk => {
                s.token = token;
                s.phase = Phase::Active;
            }
            _ => return Err(SessionError::NotSecure),
        }
        Ok(())
    }
    pub fn disconnected(&mut self, p: PlayerId, now_ms: u64) {
        if let Some(s) = self.sessions.get_mut(&p) {
            match s.phase {
                Phase::Active => s.phase = Phase::Suspended { since_ms: now_ms },
                Phase::SecureOk => s.phase = Phase::Closed,
                _ => {}
            }
        }
    }

    /// 强制关闭指定玩家会话（如踢出或封禁），清零恢复凭据。
    pub fn force_close(&mut self, p: PlayerId) {
        if let Some(s) = self.sessions.get_mut(&p) {
            s.token = 0;
            s.phase = Phase::Closed;
        }
    }

    /// Called by the host on a timeout or before allowing a fresh login.
    pub fn expire(&mut self, p: PlayerId, now_ms: u64) -> bool {
        if let Some(s) = self.sessions.get_mut(&p) {
            if let Phase::Suspended { since_ms } = s.phase {
                if now_ms
                    .checked_sub(since_ms)
                    .is_some_and(|dt| dt >= self.cfg.suspend_ms)
                {
                    s.token = 0;
                    s.phase = Phase::Closed;
                    return true;
                }
            }
        }
        false
    }
    pub fn resume(
        &mut self,
        p: PlayerId,
        token: u64,
        client_version: u64,
        now_ms: u64,
        snapshot_bytes: u64,
    ) -> Result<ResumePlan, SessionError> {
        self.expire(p, now_ms);
        let s = self
            .sessions
            .get_mut(&p)
            .ok_or(SessionError::UnknownPlayer)?;
        match s.phase {
            Phase::Active => return Err(SessionError::AlreadyActive),
            Phase::Closed => return Err(SessionError::Expired),
            Phase::Suspended { since_ms } => {
                if token != s.token {
                    return Err(SessionError::BadToken);
                }
                if now_ms < since_ms {
                    return Err(SessionError::TimeReversed);
                }
            }
            _ => return Err(SessionError::NotSecure),
        }
        s.phase = Phase::Active;
        Ok(self.log.plan(client_version, snapshot_bytes))
    }

    pub fn submit(&mut self, p: PlayerId, op: OpId, d: Digest) -> Result<Admit, Gate> {
        let phase = self.phase(p);
        if phase != Phase::Active {
            return Err(Gate::NotReady(phase));
        }
        Ok(self.table.admit(p, op, d))
    }
    // An admitted operation can finish after disconnect.
    pub fn commit(&mut self, p: PlayerId, op: OpId, result: Vec<u8>) -> Result<(), SessionError> {
        self.table.commit(p, op, result)
    }
    /// 提交带共享回复体的回执。
    pub fn commit_shared(
        &mut self,
        p: PlayerId,
        op: OpId,
        head: Vec<u8>,
        body: Arc<[u8]>,
    ) -> Result<(), SessionError> {
        self.table.commit_shared(p, op, head, body)
    }
    pub fn abort(&mut self, p: PlayerId, op: OpId) {
        self.table.abort(p, op)
    }
    pub fn ack(&mut self, p: PlayerId, up_to: OpId) -> Result<(), Gate> {
        let phase = self.phase(p);
        if phase != Phase::Active {
            return Err(Gate::NotReady(phase));
        }
        self.table.ack(p, up_to);
        Ok(())
    }
    pub fn world_advanced(&mut self, version: u64, delta_bytes: u64) {
        self.log.record(version, delta_bytes)
    }
}
