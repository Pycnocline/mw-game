//! 世界运行实例：装配系统、调度步进、命令提交、快照只读视图、确定性摘要与持久化。

mod events;
mod exec;
mod names;
mod packs;
mod steady;

pub use steady::{SteadyContext, SteadySpan};

use crate::command::{CommandError, CommandLog, Lookup, RawCmd, Receipt};
use crate::context::{Event, Views};
use crate::module::{BuildError, Builder, PackPlan, SavedPacks, WorldConfig};
use crate::persist::{load_world, save_world, LoadReport, SaveError};
use crate::registry::{Handle, NameTable, Registry};
use crate::schedule::{self, Batch};
use mw_save::StateStore;
use std::collections::BTreeMap;
use std::sync::Arc;

/// 推进一次或一段游戏时间后的统计，仅作性能观察，不得影响游戏规则。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct StepReport {
    /// 经过的固定步数。
    pub ticks: u32,
    /// 实际被唤醒并执行 `tick` 的系统次数。
    pub systems_run: u32,
    /// 实际执行过系统的批次数。
    pub batches: u32,
    /// 单批最大墙钟耗时，单位纳秒。
    pub max_batch_ns: u64,
}

/// 运行推进期间的致命逻辑错误。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunError {
    /// 系统请求了不大于当前时刻的唤醒时间，会导致时钟停滞。
    InvalidWake {
        /// 发出非法唤醒的系统名。
        system: &'static str,
        /// 请求的唤醒时刻。
        at: u64,
        /// 当前世界时刻。
        now: u64,
    },
    /// 推进目标超出 `u64` 毫秒上限。
    ClockOverflow,
}

/// 持有全部状态、注册表、调度计划与命令账本的唯一权威世界实例。
pub struct World {
    pub(crate) guards: Vec<crate::joint::Guard>,
    pub(crate) joints: Vec<crate::joint::Joint>,
    pub(crate) cfg: WorldConfig,
    pub(crate) now_ms: u64,
    pub(crate) registry: Registry,
    pub(crate) migrations: mw_migrate::Registry,
    pub(crate) batches: Vec<Batch>,
    pub(crate) views: Views,
    pub(crate) incoming: Vec<Event>,
    pub(crate) next_seq: u64,
    pub(crate) dropped_events: u64,
    pub(crate) commands: CommandLog,
    /// 最近一次读档的持久名称表，含本次未装配的条目。保存时只追加不重排。
    pub(crate) persisted_tables: BTreeMap<String, NameTable>,
    pub(crate) kept_domains: BTreeMap<String, (u64, Option<u64>)>,
    pub(crate) pack_plan: Option<PackPlan>,
    pub(crate) saved_packs: SavedPacks,
    pub(crate) pool: Option<Arc<rayon::ThreadPool>>,
    #[cfg(feature = "telemetry")]
    pub(crate) telemetry: Option<mw_telemetry::Telemetry>,
}

impl World {
    pub(crate) fn new(
        b: Builder,
        shared_pool: Option<Arc<rayon::ThreadPool>>,
    ) -> Result<Self, BuildError> {
        let registry = b.registry.freeze()?;
        let batches = schedule::compile(b.nodes)?;
        let pool = match (b.cfg.threads > 1, shared_pool) {
            (false, _) => None,
            (true, Some(p)) => Some(p),
            (true, None) => Some(Arc::new(
                rayon::ThreadPoolBuilder::new()
                    .num_threads(b.cfg.threads)
                    .build()
                    .map_err(|e| BuildError::Pool(e.to_string()))?,
            )),
        };
        let mut views = Views::new();
        for batch in &batches {
            for node in &batch.nodes {
                views.insert(node.name, (node.revision, node.system.snapshot()));
            }
        }
        Ok(Self {
            cfg: b.cfg,
            joints: Vec::new(),
            guards: Vec::new(),
            now_ms: 0,
            registry,
            migrations: b.migrations,
            batches,
            views,
            incoming: Vec::new(),
            next_seq: 0,
            dropped_events: 0,
            commands: CommandLog::default(),
            persisted_tables: BTreeMap::new(),
            kept_domains: BTreeMap::new(),
            pack_plan: None,
            saved_packs: SavedPacks::default(),
            pool,
            #[cfg(feature = "telemetry")]
            telemetry: None,
        })
    }

    /// 挂接运行时遥测中枢，用于记录调度批次分段耗时。
    #[cfg(feature = "telemetry")]
    pub fn set_telemetry(&mut self, telemetry: mw_telemetry::Telemetry) {
        self.telemetry = Some(telemetry);
    }

    /// 当前整数游戏毫秒。
    pub fn now_ms(&self) -> u64 {
        self.now_ms
    }

    /// 配置的固定步长，单位毫秒。
    pub fn tick_ms(&self) -> u32 {
        self.cfg.tick_ms
    }

    /// 当前待运行系统中严格晚于 `now_ms` 的最早唤醒时刻。
    pub fn next_wake_ms(&self) -> Option<u64> {
        self.batches
            .iter()
            .flat_map(|b| &b.nodes)
            .filter_map(|n| n.due)
            .filter(|&d| d > self.now_ms)
            .min()
    }

    /// 冻结后的只读分类注册表。
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// 查询某个种类的冻结名称表。
    pub fn names(&self, kind: &str) -> Option<&NameTable> {
        self.registry.names(kind)
    }

    /// 将稳定内容标识换算为当前世界的稠密句柄。
    pub fn handle(&self, kind: &str, id: &str) -> Option<Handle> {
        self.registry.handle(kind, id)
    }

    /// 累计因保留一步仍未被任何系统读取而丢弃的事件总数。
    pub fn dropped_events(&self) -> u64 {
        self.dropped_events
    }

    /// 查询指定系统当前的快照修订号。
    pub fn revision(&self, system: &str) -> Option<u64> {
        self.views.get(system).map(|(rev, _)| *rev)
    }

    /// 读取首个匹配该快照类型的系统只读视图及其修订号，不会触发快照重建。
    pub fn snapshot<S: Send + Sync + 'static>(&self) -> Option<(u64, &S)> {
        for (rev, value) in self.views.values() {
            if let Some(typed) = value.downcast_ref::<S>() {
                return Some((*rev, typed));
            }
        }
        None
    }

    /// 按系统名称读取指定类型的只读快照及其修订号。
    pub fn snapshot_of<S: Send + Sync + 'static>(&self, system: &str) -> Option<(u64, &S)> {
        let (rev, value) = self.views.get(system)?;
        Some((*rev, value.downcast_ref::<S>()?))
    }

    /// 按幂等账本和预期修订号提交一条外部命令。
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
        for guard in &self.guards {
            guard(self, &cmd).map_err(CommandError::Rejected)?;
        }
        let committed = crate::joint::between_ticks(self, &cmd)?;
        let tick_ms = u64::from(self.cfg.tick_ms);
        let target_node = self
            .batches
            .iter_mut()
            .flat_map(|b| b.nodes.iter_mut())
            .find(|n| n.name == cmd.target)
            .expect("已核对系统和修订");
        let output = match committed {
            Some(output) => output,
            None => target_node
                .system
                .command_as(cmd.player, self.now_ms, &cmd.payload)
                .map_err(CommandError::Rejected)?,
        };
        target_node.revision += 1;
        let now = self.now_ms;
        target_node.due = crate::joint::next_due(
            target_node.system.wake_after_command(now),
            target_node.due,
            now,
            tick_ms,
        );
        if let Some(entry) = self.views.get_mut(target_node.name) {
            entry.0 = target_node.revision;
            entry.1 = target_node.system.snapshot();
        }
        let receipt = Receipt {
            revision: target_node.revision,
            output,
        };
        self.commands.record(&cmd, receipt.clone());
        Ok(receipt)
    }

    /// 推进一个固定步长 `tick_ms`。
    pub fn step(&mut self) -> Result<StepReport, RunError> {
        self.advance(u64::from(self.cfg.tick_ms))
    }

    /// 推进指定的整数游戏毫秒，跳过没有任何系统到期的空步。
    pub fn advance(&mut self, ms: u64) -> Result<StepReport, RunError> {
        exec::advance(self, ms)
    }

    /// 计算当前全部系统状态与世界时钟的确定性 64 位摘要。
    pub fn digest(&self) -> u64 {
        let mut nodes = Vec::new();
        for batch in &self.batches {
            for node in &batch.nodes {
                nodes.push(node);
            }
        }
        nodes.sort_unstable_by_key(|n| n.name);

        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        feed(&mut h, &self.now_ms.to_le_bytes());
        // 未消费事件计数是宿主诊断，瞬时通知不会随存档回放。
        // 保留原零计数的摘要格式，不让观察者数量改变业务摘要。
        feed(&mut h, &0_u64.to_le_bytes());
        for node in nodes {
            feed(&mut h, node.name.as_bytes());
            feed(&mut h, &node.version.to_le_bytes());
            feed(&mut h, &node.revision.to_le_bytes());
            let bytes = node.system.save();
            feed(&mut h, &(bytes.len() as u64).to_le_bytes());
            feed(&mut h, &bytes);
        }
        h
    }

    /// 将当前世界时钟、注册表名称表、命令账本和各系统域写入存储。
    pub fn save(&self, store: &mut dyn StateStore) -> Result<(), SaveError> {
        save_world(self, store)
    }

    /// 从存储校验、迁移并原子恢复全部系统状态，保留未启用模块域。
    pub fn load(&mut self, store: &mut dyn StateStore) -> Result<LoadReport, SaveError> {
        load_world(self, store)
    }
}
