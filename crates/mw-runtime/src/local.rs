//! 单机世界的借用式阶段调度。场景和背包只借一帧，设备和命令回执跨帧归宿主管理。
//! 沿用 World 的阶段、命令、修订和存储接口。共享同一现场的系统串行执行。
use crate::command::{CommandLog, Lookup};
use crate::{valid_id, CommandError, RawCmd, Reader, Receipt, Stage, StateStore, Writer};
use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

const DOMAIN: &str = "runtime_local";

/// 只读时间范围。每一阶段看到相同的起止时刻，单位毫秒。
#[derive(Debug, Clone, Copy)]
pub struct Interval {
    /// 推进前的游戏时刻。
    pub from: u64,
    /// 本轮结算的目标时刻。
    pub to: u64,
}

/// 借用场景的模块回调。返回是否使该模块的读视图失效。
pub type Step<S> = for<'a> fn(&mut S, &mut <S as LocalState>::Frame<'a>, Interval) -> bool;

/// 一个模块可以在多个阶段参加调度，每阶段最多一次。同阶段依声明顺序串行。
pub struct Hook<S: LocalState>(pub &'static str, pub Stage, pub Step<S>);

/// 一组共享地形和生产现场的本地模块。每种存档内容只由一处持有者读写。
pub trait LocalState: Sized + 'static {
    /// 场景和玩家临时借用，生命周期可独立于玩家持有的物品表。
    type Frame<'a>;
    /// 对外发布的只读业务视图。
    type View;
    /// 声明参加各阶段的回调。依赖同一可变资源时先声明的先执行。
    fn hooks() -> Vec<Hook<Self>>;
    /// 命令已经通过幂等和修订检查。业务检查失败不得写入。
    fn command(&mut self, cmd: &RawCmd, now_ms: u64) -> Result<Vec<u8>, String>;
    /// 同一个系统写入的其他共享资源。例如加工时同时消耗电力和运输。
    fn writes(_id: &str) -> &'static [&'static str] {
        &[]
    }
    /// 随旧存档时钟定位尚未接到方块的设备，禁止再次支付已经完成的生产。
    fn align(&mut self, _now_ms: u64, _store: &mut dyn StateStore) -> Result<(), String> {
        Ok(())
    }
    /// 从当前的唯一状态生成摘要。
    fn view(&self, now_ms: u64) -> Self::View;
    /// 将各设备域保存到同一存储，返回失败的域和原因。
    fn save_domains(&mut self, store: &mut dyn StateStore) -> Vec<String>;
}

/// 持有现场状态、阶段表、游戏时钟和命令账本。外部地形不会克隆到另一份世界。
pub struct LocalWorld<S: LocalState> {
    state: S,
    hooks: Vec<Hook<S>>,
    revisions: BTreeMap<String, u64>,
    disabled: BTreeSet<String>,
    commands: CommandLog,
    now_ms: u64,
    remainder_ns: u32,
}

impl<S: LocalState> LocalWorld<S> {
    /// 装配已按旧域或新域读入的现场。没有宿主域的旧档沿用设备时钟。
    pub fn new(state: S, now_ms: u64) -> Result<Self, String> {
        let mut hooks = S::hooks();
        hooks.sort_by_key(|h| h.1);
        let mut revisions = BTreeMap::new();
        let mut seen = BTreeSet::new();
        for Hook(id, stage, _) in &hooks {
            if !valid_id(id) || !seen.insert((*id, *stage)) {
                return Err(format!("无效或重复的阶段回调 {id} {stage:?}"));
            }
            revisions.insert((*id).to_owned(), 0);
        }
        Ok(Self {
            state,
            hooks,
            revisions,
            disabled: BTreeSet::new(),
            commands: CommandLog::default(),
            now_ms,
            remainder_ns: 0,
        })
    }

    /// 在装配时停用一条接线，保留其状态和旧回执；恢复时不追赶停用时间。
    pub fn disable(&mut self, id: &str) -> Result<(), String> {
        if !self.revisions.contains_key(id) {
            return Err(format!("未知模块 {id}"));
        }
        self.disabled.insert(id.to_owned());
        Ok(())
    }

    /// 当前启用的模块标识列表（按标识排序，不含已停用模块）。
    pub fn enabled_modules(&self) -> Vec<String> {
        self.revisions
            .keys()
            .filter(|id| !self.disabled.contains(id.as_str()))
            .cloned()
            .collect()
    }

    /// 读取现场，适用于旧界面的只读借用。
    pub fn state(&self) -> &S {
        &self.state
    }

    fn bump_writes(&mut self, id: &str) {
        for &other in S::writes(id) {
            if let Some(rev) = self.revisions.get_mut(other) {
                *rev = rev.saturating_add(1);
            }
        }
    }

    /// 本机同步交互取得可变借用时使目标模块的旧视图失效。
    pub fn edit(&mut self, id: &str) -> Option<&mut S> {
        if self.disabled.contains(id) {
            return None;
        }
        let revision = self.revisions.get_mut(id)?;
        *revision = revision.saturating_add(1);
        self.bump_writes(id);
        Some(&mut self.state)
    }

    /// 当前时刻，不含不足一毫秒的展示时间。
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    fn next_interval(&self, elapsed: Duration) -> (Interval, u32) {
        let ns = elapsed.as_nanos() + u128::from(self.remainder_ns);
        let delta = u64::try_from(ns / 1_000_000).unwrap_or(u64::MAX);
        let time = Interval {
            from: self.now_ms,
            to: self.now_ms.saturating_add(delta),
        };
        (time, (ns % 1_000_000) as u32)
    }

    /// 帧前交互和生物推进使用与 [`Self::advance`] 相同的区间。
    /// 只读预览不消耗余量，调用方随后用同一段时长推进一次。
    pub fn preview_interval(&self, elapsed: Duration) -> Interval {
        self.next_interval(elapsed).0
    }

    /// 按毫秒结算，保留帧间的纳秒余量。零时长仍处理方块和交互事件。
    pub fn advance(&mut self, elapsed: Duration, frame: &mut S::Frame<'_>) {
        self.advance_where(elapsed, frame, |_, _| true);
    }

    /// 同 [`Self::advance`]，只运行 `keep(模块, 阶段)` 为真的回调。时钟照常走到同一时刻，
    /// 被跳过的回调不改修订。用于只让工业、农畜等与空间无关的回调追赶游戏时间。
    pub fn advance_where(
        &mut self,
        elapsed: Duration,
        frame: &mut S::Frame<'_>,
        keep: impl Fn(&str, Stage) -> bool,
    ) {
        let (time, remainder_ns) = self.next_interval(elapsed);
        self.remainder_ns = remainder_ns;
        for Hook(id, stage, call) in &self.hooks {
            if !self.disabled.contains(*id)
                && keep(id, *stage)
                && call(&mut self.state, frame, time)
            {
                let rev = self.revisions.get_mut(*id).expect("阶段已注册");
                *rev = rev.saturating_add(1);
                for &other in S::writes(id) {
                    if let Some(rev) = self.revisions.get_mut(other) {
                        *rev = rev.saturating_add(1);
                    }
                }
            }
        }
        self.now_ms = time.to;
    }

    /// 不足一毫秒的纳秒余量（0..1_000_000）。
    pub fn remainder_ns(&self) -> u32 {
        self.remainder_ns
    }

    /// 换维时把活动实例的余量交给新的活动实例，使唯一的全局时钟不因切换丢失亚毫秒时间。
    /// 超出一毫秒的值会被拒绝，返回 `false`。
    pub fn set_remainder_ns(&mut self, ns: u32) -> bool {
        let ok = ns < 1_000_000;
        if ok {
            self.remainder_ns = ns;
        }
        ok
    }

    /// 当前模块修订。停用的模块不接收新命令。
    pub fn revision(&self, id: &str) -> Option<u64> {
        self.revisions
            .get(id)
            .copied()
            .filter(|_| !self.disabled.contains(id))
    }

    /// 读取当前设备视图，不复制可变的设备或世界。
    pub fn snapshot(&self) -> S::View {
        self.state.view(self.now_ms)
    }

    /// 同一玩家的同一操作最多执行一次，旧回执也适用于暂时停用的模块。
    pub fn submit(&mut self, cmd: RawCmd) -> Result<Receipt, CommandError> {
        match self.commands.lookup(&cmd) {
            Lookup::Hit(receipt) => return Ok(receipt),
            Lookup::Conflict => return Err(CommandError::Conflict),
            Lookup::Retired => return Err(CommandError::Rejected("操作编号已退役".into())),
            Lookup::Miss => {}
        }
        let actual = self
            .revision(&cmd.target)
            .ok_or_else(|| CommandError::UnknownTarget(cmd.target.clone()))?;
        if cmd.expected_revision != actual {
            return Err(CommandError::Stale {
                expected: cmd.expected_revision,
                actual,
            });
        }
        let revision = actual
            .checked_add(1)
            .ok_or_else(|| CommandError::Rejected("修订号溢出".into()))?;
        let output = self
            .state
            .command(&cmd, self.now_ms)
            .map_err(CommandError::Rejected)?;
        let receipt = Receipt { revision, output };
        self.revisions.insert(cmd.target.clone(), revision);
        self.bump_writes(&cmd.target);
        self.commands.record(&cmd, receipt.clone());
        Ok(receipt)
    }

    /// 在所有设备保存成功后再写共同的时钟、修订和回执。
    pub fn save(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut failed = self.state.save_domains(store);
        if !failed.is_empty() {
            return failed;
        }
        let mut w = Writer::new();
        w.u32(1)
            .u64(self.now_ms)
            .u32(self.remainder_ns)
            .u32(self.revisions.len() as u32);
        for (id, rev) in &self.revisions {
            w.str(id).u64(*rev);
        }
        self.commands.encode(&mut w);
        if let Err(e) = store.write_state(DOMAIN, &w.finish()) {
            failed.push(format!("{DOMAIN}：{e}"));
        }
        failed
    }

    /// 装配时读入宿主元数据，再由设备按该时钟恢复各自的业务状态。
    pub fn restore_clock(&mut self, store: &mut dyn StateStore) -> Result<(), String> {
        let Some(bytes) = store.read_state(DOMAIN).map_err(|e| e.to_string())? else {
            return Ok(());
        };
        let mut r = Reader::new(&bytes);
        if r.u32()? != 1 {
            return Err("不支持的单机运行时存档版本".into());
        }
        let now_ms = r.u64()?;
        let remainder_ns = r.u32()?;
        if remainder_ns >= 1_000_000 || now_ms < self.now_ms {
            return Err("单机运行时存档时钟无效".into());
        }
        let mut saved = BTreeMap::new();
        for _ in 0..r.u32()? {
            let id = r.str()?;
            if !valid_id(id) || saved.insert(id, r.u64()?).is_some() {
                return Err(format!("重复或无效的模块 {id}"));
            }
        }
        let commands = CommandLog::decode(&mut r)?;
        if !r.is_empty() {
            return Err("单机运行时存档含有尾部数据".into());
        }
        self.state.align(now_ms, store)?;
        for (id, rev) in &mut self.revisions {
            *rev = saved.get(id.as_str()).copied().unwrap_or(0);
        }
        self.now_ms = now_ms;
        self.remainder_ns = remainder_ns;
        self.commands = commands;
        Ok(())
    }
}
