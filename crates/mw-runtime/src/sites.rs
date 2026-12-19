//! 按方块独立存档的站点系统。命令统一为“操作 x y z 参数…”，place 在空格安装。
//! 每个位置单独记录上次结算时间与预约，不会因为其他位置的命令分割业务周期。
use crate::{BlockPos, Context, Reader, RegionGrid, System, Wake, Writer};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// 站点对宿主开放的只读视图。快照没有站点的可写句柄。
pub type SiteViews<V> = BTreeMap<BlockPos, Arc<V>>;

/// 单个站点发生可观察变化的通知。真实交付始终以站点账目为准。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SiteChanged {
    /// 所属系统标识。
    pub system: &'static str,
    /// 发生变化的位置。
    pub pos: BlockPos,
    /// 结算时刻。
    pub at_ms: u64,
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

mod command;
mod shard;

/// 一条玩法线的方块组件表、绝对时间队列与快照缓存。
pub struct Sites<S: Site> {
    reads: &'static [&'static str],
    sample: Option<fn(&mut S, &Context<'_>) -> bool>,
    seed: u64,
    shards: Option<(RegionGrid, usize)>,
    cells: BTreeMap<BlockPos, Entry<S>>,
    queue: BTreeSet<(u64, BlockPos)>,
    views: SiteViews<S::View>,
    /// 刚从存档恢复，尚未结算过。此时早于当前时刻的预约只可能来自停用或离线期间。
    resumed: bool,
}

impl<S: Site> Sites<S> {
    /// 使用构建器的世界种子建立空站点集。
    pub fn new(seed: u64) -> Self {
        Self {
            seed,
            shards: None,
            reads: &[],
            sample: None,
            cells: BTreeMap::new(),
            queue: BTreeSet::new(),
            views: BTreeMap::new(),
            resumed: false,
        }
    }
    /// 到期时先读取声明过的上游快照，再按相同毫秒结算本站。读者在存档恢复后保持装配。
    pub fn observing(
        mut self,
        reads: &'static [&'static str],
        sample: fn(&mut S, &Context<'_>) -> bool,
    ) -> Self {
        self.reads = reads;
        self.sample = Some(sample);
        self
    }
    /// 到期站点按区域分组并行结算。站点相互独立，所以结果与串行逐字节一致：
    /// 通知按（时刻，位置）排序，视图以最后一次变化为准。到期站点少于 `min_due` 时仍走串行。
    /// 与 [Sites::observing] 互斥，后者需要同一上下文，设置后忽略分区。
    pub fn sharded(mut self, grid: RegionGrid, min_due: usize) -> Self {
        self.shards = Some((grid, min_due));
        self
    }
    fn wake(&self) -> Wake {
        self.queue.first().map_or(Wake::Idle, |(t, _)| Wake::At(*t))
    }
    fn install(&mut self, pos: BlockPos, mut row: Entry<S>) {
        if let Some(at) = self.cells.get(&pos).and_then(|e| e.due) {
            self.queue.remove(&(at, pos));
        }
        row.schedule(row.at);
        if let Some(at) = row.due {
            self.queue.insert((at, pos));
        }
        self.views.insert(pos, Arc::new(row.state.view()));
        self.cells.insert(pos, row);
    }
    /// 拆除站点，同时清理账目、视图与预约队列。
    fn uninstall(&mut self, pos: BlockPos) {
        if let Some(row) = self.cells.remove(&pos) {
            if let Some(at) = row.due {
                self.queue.remove(&(at, pos));
            }
        }
        self.views.remove(&pos);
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
        if let (Some((grid, min_due)), None) = (self.shards, self.sample) {
            let due = self
                .queue
                .range(..(now + 1, BlockPos::new(i32::MIN, i32::MIN, i32::MIN)))
                .count();
            if due >= min_due {
                self.tick_sharded(ctx, grid, now);
                self.resumed = false;
                return self.wake();
            }
        }
        let resumed = std::mem::take(&mut self.resumed);
        while let Some(&(due, p)) = self.queue.first() {
            if due > now {
                break;
            }
            // 恢复后逾期的预约只按当前时刻结算一次，不逐个补跑历史周期。
            let t = if resumed && due < now { now } else { due };
            self.queue.pop_first();
            let row = self.cells.get_mut(&p).expect("队列只包含已安装的站点");
            let changed = self
                .sample
                .is_some_and(|sample| sample(&mut row.state, ctx));
            if row.state.advance(row.at, t, self.seed) || changed {
                self.views.insert(p, Arc::new(row.state.view()));
                ctx.changed();
                ctx.emit(SiteChanged {
                    system: S::ID,
                    pos: p,
                    at_ms: t,
                });
            }
            row.schedule(t);
            if let Some(next) = row.due {
                self.queue.insert((next, p));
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
        self.views.clone()
    }
    fn save(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u32(self.cells.len() as u32);
        for (p, row) in &self.cells {
            w.i32(p.x)
                .i32(p.y)
                .i32(p.z)
                .u64(row.at)
                .bytes(&row.state.encode());
        }
        w.finish()
    }
    fn restore(&self, version: u32, bytes: &[u8]) -> Result<Self, String> {
        if version != S::VERSION {
            return Err("站点版本不匹配".into());
        }
        let mut r = Reader::new(bytes);
        let mut out = Self::new(self.seed);
        out.shards = self.shards;
        out.reads = self.reads;
        out.sample = self.sample;
        out.resumed = true;
        for _ in 0..r.u32()? {
            let p = BlockPos::new(r.i32()?, r.i32()?, r.i32()?);
            if out.cells.contains_key(&p) {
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
        Ok(out)
    }
}
