//! 按方块独立存档的站点系统。命令统一为“操作 x y z 参数…”，place 在空格安装。
//! 每个位置单独记录上次结算时间与预约，不会因为其他位置的命令分割业务周期。
use crate::{BlockPos, Context, Reader, RegionGrid, System, Wake};
use std::collections::BTreeMap;
use std::sync::Arc;

/// 站点对宿主开放的只读视图。快照没有站点的可写句柄。
pub type SiteViews<V> = BTreeMap<BlockPos, Arc<V>>;

/// 单个站点在某一时刻发生的可观察变化。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteChange {
    /// 结算时刻。
    pub at_ms: u64,
    /// 发生变化的位置。
    pub pos: BlockPos,
}

/// 一次调度内所有站点变化的批量通知，每个系统每次调度最多发出一条，没有变化时不发。
/// `changes` 严格按（时刻，位置）升序，与线程数和分区无关。真实交付始终以站点账目为准。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SitesChanged {
    /// 所属系统标识。
    pub system: &'static str,
    /// 本次调度内发生的变化，按（时刻，位置）升序。
    pub changes: Vec<SiteChange>,
}

impl SitesChanged {
    /// 有变化时发出一条批量通知。变化列表会先排序。
    pub(crate) fn emit(ctx: &mut Context<'_>, system: &'static str, mut changes: Vec<SiteChange>) {
        if changes.is_empty() {
            return;
        }
        changes.sort_unstable_by_key(|c| (c.at_ms, c.pos));
        ctx.emit(Self { system, changes });
    }
}

/// 从字符串读取一个参数，不接受缺失、越界或带后缀的数。
pub fn parse<T: std::str::FromStr>(s: &str) -> Result<T, String> {
    s.parse().map_err(|_| format!("参数 {s} 格式或范围错误"))
}

/// 只有相互独立、声明完整状态和下一次到期时间的站点才使用这个宿主。
/// 多个位置共享资源或需要全局分配的模块应自行实现 [System]。
pub trait Site: Clone + Send + Sync + 'static {
    /// 模块、系统与存档域共用的稳定标识。
    const ID: &'static str;
    /// 站点二进制状态的版本号。
    const VERSION: u32 = 1;
    /// 可以安全跨线程使用的视图。
    type View: Send + Sync + 'static;
    /// 在空格创建站点。参数不含操作名和坐标。
    fn place(args: &[&str]) -> Result<Self, String>;
    /// 执行除 place 与 dismantle 之外的操作。失败时宿主丢弃本次尝试。
    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String>;
    /// 带认证调用者的 place。`None` 表示命令没有经过宿主认证。默认忽略身份。
    fn place_by(player: Option<u64>, args: &[&str]) -> Result<Self, String> {
        let _ = player;
        Self::place(args)
    }
    /// 带认证调用者的 edit。涉及所有权的站点应覆盖它，而不是信任载荷里的自报身份。
    fn edit_by(&mut self, player: Option<u64>, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        let _ = player;
        self.edit(op, args)
    }
    /// 拆除前的校验与回执（例如退还物品）。返回错误则站点保持原样。默认允许拆除。
    fn dismantle(&mut self, player: Option<u64>) -> Result<Vec<u8>, String> {
        let _ = player;
        Ok(Vec::new())
    }
    /// 下次结算还需多少毫秒。返回 None 休眠到新命令。
    fn delay_ms(&self, now: u64) -> Option<std::num::NonZeroU64>;
    /// 以整数游戏时间推进。返回视图是否需要刷新。
    fn advance(&mut self, from: u64, to: u64, seed: u64) -> bool;
    /// 生成本位置的只读视图。
    fn view(&self) -> Self::View;
    /// 保存站点私有状态，时钟和坐标由宿主保存。
    fn encode(&self) -> Vec<u8>;
    /// 还原并校验单个站点的私有状态。
    fn decode(bytes: &[u8]) -> Result<Self, String>;
}

/// 按绝对时间的下一整秒唤醒，适合按秒计量的独立设备。
pub fn next_second(now: u64) -> Option<std::num::NonZeroU64> {
    std::num::NonZeroU64::new(1000 - now % 1000)
}

#[derive(Clone)]
struct Entry<S> {
    state: S,
    at: u64,
    due: Option<u64>,
}
impl<S: Site> Entry<S> {
    fn schedule(&mut self, now: u64) {
        self.at = now;
        self.due = self
            .state
            .delay_ms(now)
            .and_then(|n| now.checked_add(n.get()));
    }
}

mod bucket;
mod command;
pub mod craft_link;
pub mod power_link;
mod shard;
pub mod specimen;
pub mod supply_link;
mod views;
pub mod world_link;

use bucket::Storage;
use views::Views;

/// 到期站点的上游读取函数，可自带只由上游快照推出的缓存。返回视图是否需要刷新。
pub type Sampler<S> = Box<dyn FnMut(&mut S, &Context<'_>) -> bool + Send + Sync>;

/// 为一个系统实例造读取函数。
pub type MakeSampler<S> = fn() -> Sampler<S>;

/// 一条玩法线的方块组件表、绝对时间队列与快照缓存。
pub struct Sites<S: Site> {
    reads: &'static [&'static str],
    /// 造读取函数的办法与本实例的那一个。读档得到的实例另造，不沿用旧世界的缓存。
    sample: Option<(MakeSampler<S>, Sampler<S>)>,
    seed: u64,
    storage: Storage<S>,
    views: Views<S::View>,
    /// 刚从存档恢复，尚未结算过。此时早于当前时刻的预约只可能来自停用或离线期间。
    resumed: bool,
}

impl<S: Site> Sites<S> {
    /// 使用构建器的世界种子建立空站点集。
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            reads: &[],
            sample: None,
            storage: Storage::flat(),
            views: Views::new(),
            resumed: false,
        }
    }
    /// 到期时先读取声明过的上游快照，再按相同毫秒结算本站。读者在存档恢复后保持装配。
    /// `sample` 为每个系统实例造一个读取函数。
    pub fn observing(mut self, reads: &'static [&'static str], sample: fn() -> Sampler<S>) -> Self {
        self.reads = reads;
        self.sample = Some((sample, sample()));
        self.storage = std::mem::replace(&mut self.storage, Storage::flat()).into_flat();
        self
    }
    /// 到期站点按区域分组并行结算。站点相互独立，所以结果与串行逐字节一致：
    /// 通知按（时刻，位置）排序，视图以最后一次变化为准。到期站点少于 `min_due` 时仍走串行。
    /// 与 [Sites::observing] 互斥，后者需要同一上下文，设置后忽略分区。
    pub fn sharded(mut self, grid: RegionGrid, min_due: usize) -> Self {
        if self.sample.is_none() {
            self.storage =
                std::mem::replace(&mut self.storage, Storage::flat()).into_bucketed(grid, min_due);
        }
        self
    }
    fn wake(&self) -> Wake {
        self.storage.wake()
    }
    fn install(&mut self, pos: BlockPos, row: Entry<S>) {
        let view = self.storage.install(pos, row);
        self.views.set(pos, view);
    }
    /// 拆除站点，同时清理账目、视图与预约队列。
    fn uninstall(&mut self, pos: BlockPos) {
        self.storage.uninstall(pos);
        self.views.remove(pos);
    }
}

impl<S: Site> System for Sites<S> {
    type Snapshot = SiteViews<S::View>;
    fn name(&self) -> &'static str {
        S::ID
    }
    fn version(&self) -> u32 {
        S::VERSION
    }
    fn reads(&self) -> &[&'static str] {
        self.reads
    }
    fn first_wake(&self) -> Wake {
        self.wake()
    }
    fn wake_after_command(&self, _: u64) -> Option<Wake> {
        Some(self.wake())
    }
    fn tick(&mut self, ctx: &mut Context<'_>) -> Wake {
        let now = ctx.now_ms();
        let resumed = std::mem::take(&mut self.resumed);
        let hot = ctx.hot();
        match &mut self.storage {
            Storage::Bucketed(b) => {
                shard::tick_bucketed(ctx, b, &mut self.views, self.seed, resumed, now);
                return b.wake();
            }
            Storage::Flat { cells, queue } => {
                let (grid, mut batch, mut due_n) = (
                    RegionGrid::new(RegionGrid::DEFAULT_SHIFT),
                    hot.batch(),
                    0u64,
                );
                while let Some(&(due, p)) = queue.first() {
                    if due > now {
                        break;
                    }
                    // 恢复后逾期的预约只按当前时刻结算一次，不逐个补跑历史周期。
                    let t = if resumed && due < now { now } else { due };
                    queue.pop_first();
                    let row = cells.get_mut(&p).expect("队列只包含已安装的站点");
                    let clock = hot.site_clock();
                    let changed = self
                        .sample
                        .as_mut()
                        .is_some_and(|(_, sample)| sample(&mut row.state, ctx));
                    let advanced = row.state.advance(row.at, t, self.seed);
                    batch.site(clock, S::ID, grid, p);
                    due_n += 1;
                    if advanced || changed {
                        self.views.settled(t, p, Arc::new(row.state.view()));
                        ctx.changed();
                    }
                    row.schedule(t);
                    if let Some(next) = row.due {
                        queue.insert((next, p));
                    }
                }
                hot.flush(batch);
                ctx.add_work(due_n);
                SitesChanged::emit(ctx, S::ID, self.views.take_changes());
            }
        }
        self.wake()
    }
    fn command(&mut self, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.run_command(None, now, bytes)
    }
    fn command_as(&mut self, player: u64, now: u64, bytes: &[u8]) -> Result<Vec<u8>, String> {
        self.run_command(Some(player), now, bytes)
    }
    fn snapshot(&self) -> Self::Snapshot {
        self.views.snapshot()
    }
    fn refresh_snapshot(&mut self, previous: &mut Self::Snapshot) {
        self.views.refresh(previous);
    }
    fn upstream_replaced(&mut self) {
        if let Some((make, sample)) = &mut self.sample {
            *sample = make();
        }
    }
    fn save(&self) -> Vec<u8> {
        self.storage.save()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != S::VERSION {
            return Err("站点版本不匹配".into());
        }
        let mut r = Reader::new(bytes);
        let mut out = Self {
            reads: self.reads,
            sample: self.sample.as_ref().map(|&(make, _)| (make, make())),
            seed: self.seed,
            storage: self.storage.empty_like(),
            views: Views::new(),
            resumed: true,
        };
        for _ in 0..r.u32()? {
            let p = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
            if out.storage.contains_key(&p) {
                return Err("存档重复占用同一位置".into());
            }
            let at = r.u64()?;
            let state = S::decode(r.bytes()?)?;
            out.install(
                p,
                Entry {
                    state,
                    at,
                    due: None,
                },
            );
        }
        if !r.is_empty() {
            return Err("站点存档尾部有多余数据".into());
        }
        out.views.settle();
        Ok(out)
    }
}
