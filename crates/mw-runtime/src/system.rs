//! 一个系统持有自己的状态。只有系统本身可以推进、处理命令和编码这份状态。
use crate::context::Event;
pub(crate) use crate::erased::Erased;
use crate::paged::{PagedState, SavedPage};
use crate::Context;

/// 固定的阶段次序。到期事件在同刻新的外部命令之前处理。
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Stage {
    /// 收集之前已提交的输入。
    Commands,
    /// 汇总本轮需求。
    PreSim,
    /// 推进游戏规则。
    #[default]
    Sim,
    /// 结算与核对。
    PostSim,
    /// 准备只读观察结果。
    Snapshot,
}

impl Stage {
    pub(crate) const ALL: [Self; 5] = [
        Self::Commands,
        Self::PreSim,
        Self::Sim,
        Self::PostSim,
        Self::Snapshot,
    ];
}

/// 一次推进完成后的调度请求。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Wake {
    /// 在下一个固定步边界运行。
    EveryTick,
    /// 在指定游戏毫秒运行，不对齐到外层步长。
    At(u64),
    /// 休眠到收到新命令。
    Idle,
}

/// 模块可以登记多个独立的系统。每个系统同时是一个版本化存档域。
pub trait System: Send + Sync + 'static {
    /// 可跨线程读取的项目自有数据。
    type Snapshot: Send + Sync + 'static;
    /// 全局唯一、跨版本稳定的名称。
    fn name(&self) -> &'static str;
    /// 存档域版本，必须大于零。
    fn version(&self) -> u32 {
        1
    }
    /// 所处阶段。
    fn stage(&self) -> Stage {
        Stage::Sim
    }
    /// 显式前置系统。依赖在构建时解析。
    fn after(&self) -> &[&'static str] {
        &[]
    }
    /// 所读的系统快照或共享资源名。读者在写者之后运行。
    fn reads(&self) -> &[&'static str] {
        &[]
    }
    /// 附加的排他资源名。自身状态默认由本系统独占。
    fn writes(&self) -> &[&'static str] {
        &[]
    }
    /// 首次运行的时间，默认从第一个固定步开始。
    fn first_wake(&self) -> Wake {
        Wake::EveryTick
    }
    /// 在游戏时刻推进。有可见变化时调用 [Context::changed]。
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake;
    /// 证明从此刻起可按完整周期跳算。要求每个固定步均唤醒、修订一次、不发事件，
    /// 且用到的上游读数在区间内恒定。不能证明则沿普通调度逐次运行。
    fn steady_span(&self, _ctx: &crate::SteadyContext<'_>) -> Option<crate::SteadySpan> {
        None
    }
    /// 按已经证明的整周期准备候选状态。不得修改原系统或共享状态。
    /// 所有参与者都准备好后才统一提交，否则回退至普通调度。
    fn steady_after(&self, _ctx: &crate::SteadyContext<'_>, _ms: u64) -> Option<Self>
    where
        Self: Sized,
    {
        None
    }
    /// 步间联合命令复制参与者之前的可选只读预检。默认放行。
    /// 仅可拒绝在联合结算后仍会以相同原因失败的命令，不得改变任何状态。
    /// 固定步边界和独立系统跳过预检，[Self::command_as] 必须自行完成全部校验。
    fn preflight_command(&self, _player: u64, _now_ms: u64, _payload: &[u8]) -> Result<(), String> {
        Ok(())
    }
    /// 先校验再写入，失败时不能更改状态。成功时自动发布新修订。
    fn command(&mut self, _now_ms: u64, _payload: &[u8]) -> Result<Vec<u8>, String> {
        Err("不接受外部命令".into())
    }
    /// 由宿主传入已验证的调用者。涉及权限的命令应使用此身份，不信任载荷自报的身份。
    fn command_as(&mut self, _player: u64, now_ms: u64, payload: &[u8]) -> Result<Vec<u8>, String> {
        self.command(now_ms, payload)
    }
    /// 成功提交命令后，可按当前状态重排下一次唤醒。指定时刻必须晚于当前时间。
    /// 返回 None 沿用原有预约，原来休眠的系统在下一固定步运行。
    fn wake_after_command(&self, _now_ms: u64) -> Option<Wake> {
        None
    }
    /// 生成完整快照。读取现有快照不会再次调用此方法。
    fn snapshot(&self) -> Self::Snapshot;
    /// 刷新运行时独占的上一版快照。调用方必须传入同一系统上一次发布的原值。
    /// 仅允许更新快照和派生缓存，不得改变模拟、唤醒或持久状态。
    /// 默认完整重建。系统初建、读档和替换实例时仍使用 [System::snapshot]。
    fn refresh_snapshot(&mut self, previous: &mut Self::Snapshot) {
        *previous = self.snapshot();
    }
    /// 世界原地读入了一份没有本系统的存档，本系统的状态照旧保留。
    /// 由上游快照推出的缓存须在此丢弃：上游已换成另一份历史，修订号可能碰巧相同。
    fn upstream_replaced(&mut self) {}
    /// 编码所有影响后续推进的状态。持久数据中的内容标识须使用稳定名称。
    fn save(&self) -> Vec<u8>;
    /// 从经迁移的存档构造新实例，全体校验成功才替换运行中的状态。
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String>
    where
        Self: Sized;
    /// 状态里持久化了运行期句柄编号时覆盖它：用 `slots.slot` 把句柄换成存档槽位再写出。
    /// 默认等同 [System::save]，适用于只存字符串名称的系统。
    fn save_mapped(&self, slots: &crate::NameRemap) -> Vec<u8> {
        let _ = slots;
        self.save()
    }
    /// 与 [System::save_mapped] 配对：用 `remap.runtime` 把存档槽位换回当前句柄，
    /// 旧名称未装配时得到 `None`，由系统决定报错或丢弃。默认等同 [System::restore]。
    fn restore_mapped(
        &self,
        version: u32,
        bytes: &[u8],
        remap: &crate::NameRemap,
    ) -> Result<Self, String>
    where
        Self: Sized,
    {
        let _ = remap;
        self.restore(version, bytes)
    }
    /// 状态很大、每次只改少数记录的系统返回分页入口，见 [PagedState]。
    /// 只在存储按代提交时启用；其他存储仍走 [System::save_mapped]。
    fn paged(&self) -> Option<&dyn PagedState> {
        None
    }
    /// 用分页读回的根数据与页构造新实例。实现了 [System::paged] 的系统必须覆盖。
    fn restore_paged(
        &self,
        version: u32,
        root: &[u8],
        pages: &[SavedPage],
        remap: &crate::NameRemap,
    ) -> Result<Self, String>
    where
        Self: Sized,
    {
        let _ = (version, root, pages, remap);
        Err("不支持分页读档".into())
    }
}

pub(crate) struct Node {
    pub name: &'static str,
    pub version: u32,
    pub stage: Stage,
    pub after: Vec<&'static str>,
    pub reads: Vec<&'static str>,
    pub writes: Vec<&'static str>,
    pub system: Box<dyn Erased>,
    pub due: Option<u64>,
    pub revision: u64,
    pub dirty: bool,
    replaced: bool,
    pub next_wake: Wake,
    pub out: Vec<Event>,
    /// 已向本系统提供过的最大事件投递序号。
    pub seen: u64,
}

impl Node {
    // 联合命令可能替换状态未变的对端。保留原修订和视图，直到下一次发布。
    pub fn replace(&mut self, system: Box<dyn Erased>) {
        self.system = system;
        self.replaced = true;
    }

    pub fn publish(&mut self, views: &mut crate::context::Views) {
        let (revision, previous) = views.get_mut(self.name).expect("建局时已发布快照");
        *revision = self.revision;
        if self.replaced {
            *previous = self.system.snapshot();
            self.replaced = false;
        } else {
            self.system.refresh_snapshot(&mut **previous);
        }
    }

    pub fn new<T: System>(system: T, due: Option<u64>) -> Self {
        let mut writes = system.writes().to_vec();
        writes.push(system.name());
        Self {
            name: system.name(),
            version: system.version(),
            stage: system.stage(),
            after: system.after().to_vec(),
            reads: system.reads().to_vec(),
            writes,
            system: Box::new(system),
            due,
            revision: 0,
            dirty: false,
            replaced: false,
            next_wake: Wake::Idle,
            out: Vec::new(),
            seen: 0,
        }
    }
}
