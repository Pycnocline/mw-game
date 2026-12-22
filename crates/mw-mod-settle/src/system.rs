//! 远行离线结算运行时系统：唤醒计划、追帧进度账本、通知压实与存档。

use crate::SETTLE_ID;
use mw_runtime::{Context, Reader, Stage, System, Wake, Writer};
use mw_settle::{NoteLog, Policy, Progress, Scheduler};
use std::collections::BTreeMap;

/// 当预约唤醒时间到达时在 `PostSim` 阶段发出的底座事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaseDue {
    /// 到期的基地或区段编号。
    pub base: u32,
    /// 预约触发的游戏毫秒。
    pub at_ms: u64,
}

/// 单个基地的追帧进度只读视图。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BaseProgress {
    /// 基地编号。
    pub base: u32,
    /// 最近活跃的游戏毫秒。
    pub last_active_ms: u64,
    /// 追帧已达进度与累计步数。
    pub progress: Progress,
    /// 是否已因超时限进入休眠。
    pub dormant: bool,
}

/// 结算系统可跨线程读取的只读快照。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SettleSnapshot {
    /// 当前系统所处游戏毫秒。
    pub now_ms: u64,
    /// 允许单次离线的最大追帧跨度，单位毫秒。
    pub max_settle_ms: u64,
    /// 待触发唤醒队列大小。
    pub pending_wakeups: usize,
    /// 自开局或读档以来累计发出的到期通知数。
    pub due_dispatched: u64,
    /// 压实日志保留的摘要条目数。
    pub note_count: usize,
    /// 所有已知基地进度，按编号升序排列。
    pub bases: Vec<BaseProgress>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct BaseRecord {
    pub last_active_ms: u64,
    pub progress: Progress,
    pub dormant: bool,
}

/// 持有结算策略、唤醒队列、基地进度和压实通知日志的系统。
pub struct SettleSystem {
    pub(crate) policy: Policy,
    pub(crate) scheduler: Scheduler,
    pub(crate) pending: BTreeMap<u32, u64>,
    pub(crate) bases: BTreeMap<u32, BaseRecord>,
    pub(crate) notes: NoteLog,
    pub(crate) due_dispatched: u64,
    pub(crate) now_ms: u64,
}

impl SettleSystem {
    /// 以指定结算策略构造系统。
    pub fn with_policy(policy: Policy) -> Self {
        Self {
            policy,
            scheduler: Scheduler::new(),
            pending: BTreeMap::new(),
            bases: BTreeMap::new(),
            notes: NoteLog::new(),
            due_dispatched: 0,
            now_ms: 0,
        }
    }

    /// 读取已压实的摘要通知报告。
    pub fn report(&self) -> mw_settle::Report {
        self.notes.report()
    }
}

impl System for SettleSystem {
    type Snapshot = SettleSnapshot;

    fn name(&self) -> &'static str {
        SETTLE_ID
    }

    fn stage(&self) -> Stage {
        Stage::PostSim
    }

    fn first_wake(&self) -> Wake {
        Wake::Idle
    }

    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let due = self.scheduler.pop_due(now);
        let changed = !due.is_empty() || self.now_ms != now;
        for (base, at_ms) in due {
            self.pending.remove(&base);
            self.due_dispatched += 1;
            ctx.emit(BaseDue { base, at_ms });
        }
        self.now_ms = now;
        if changed {
            ctx.changed();
        }
        self.scheduler.next_due().map_or(Wake::Idle, Wake::At)
    }

    /// 新预约可能早于已登记的唤醒。没有预约时沿用底座的默认安排。
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        self.scheduler.next_due().map(Wake::At)
    }

    fn command(&mut self, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.exec_cmd(now_ms, payload)
    }

    fn snapshot(&self) -> SettleSnapshot {
        let bases = self
            .bases
            .iter()
            .map(|(&base, b)| BaseProgress {
                base,
                last_active_ms: b.last_active_ms,
                progress: b.progress,
                dormant: b.dormant,
            })
            .collect();
        SettleSnapshot {
            now_ms: self.now_ms,
            max_settle_ms: self.policy.max_settle_ms,
            pending_wakeups: self.pending.len(),
            due_dispatched: self.due_dispatched,
            note_count: self.notes.report().notes.len(),
            bases,
        }
    }

    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.now_ms)
            .u64(self.due_dispatched)
            .bytes(&self.policy.encode())
            .bytes(&self.scheduler.encode())
            .bytes(&self.notes.encode())
            .u32(self.pending.len() as u32);
        for (&base, &at_ms) in &self.pending {
            w.u32(base).u64(at_ms);
        }
        w.u32(self.bases.len() as u32);
        for (&base, b) in &self.bases {
            w.u32(base)
                .u64(b.last_active_ms)
                .u8(u8::from(b.dormant))
                .bytes(&b.progress.encode());
        }
        w.finish()
    }

    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != self.version() {
            return Err(format!("不支持的结算系统版本 {version}"));
        }
        let mut r = Reader::new(bytes);
        let now_ms = r.u64()?;
        let due_dispatched = r.u64()?;
        let policy = Policy::decode(r.bytes()?).map_err(|e| format!("策略解码失败：{e:?}"))?;
        let scheduler =
            Scheduler::decode(r.bytes()?).map_err(|e| format!("调度解码失败：{e:?}"))?;
        let notes = NoteLog::decode(r.bytes()?).map_err(|e| format!("日志解码失败：{e:?}"))?;
        let p_len = r.u32()? as usize;
        let mut pending = BTreeMap::new();
        for _ in 0..p_len {
            pending.insert(r.u32()?, r.u64()?);
        }
        let b_len = r.u32()? as usize;
        let mut bases = BTreeMap::new();
        for _ in 0..b_len {
            let base = r.u32()?;
            let last_active_ms = r.u64()?;
            let dormant = r.u8()? != 0;
            let progress =
                Progress::decode(r.bytes()?).map_err(|e| format!("进度解码失败：{e:?}"))?;
            bases.insert(
                base,
                BaseRecord {
                    last_active_ms,
                    progress,
                    dormant,
                },
            );
        }
        if !r.is_empty() {
            return Err("结算存档存在多余字节".into());
        }
        Ok(Self {
            policy,
            scheduler,
            pending,
            bases,
            notes,
            due_dispatched,
            now_ms,
        })
    }
}
