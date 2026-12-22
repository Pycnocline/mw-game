//! 区块下载任务：独立于主循环运行，由近到远、多个同时取，结果交回主循环安装。
//!
//! 主线程每帧把视距内还缺的区块全要一遍。这里去重后只取服务端开放范围内的，每次挑离玩家
//! 最近的。高延迟下一问一答每个来回只拿得到一块，所以同时在途 [`PARALLEL`] 个。
use mw_network::authority::LiveClient;
use mw_network::snapshot::Transfer;
use mw_network::sync::View;
use mw_network::{Mode, RequestError};
use mw_session::OpId;
use mw_world::{BlockPos, BlockRegistry, ChunkPos};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};
use tokio::task::JoinSet;

mod queue;
use queue::Queue;
#[cfg(test)]
mod tests;

const LOOP_TICK: Duration = Duration::from_millis(20);

pub(super) enum Ask {
    /// 入场或换落点：从这里起按新范围取。序号对得上的位姿才用来移动范围中心。
    Spawn {
        at: ChunkPos,
        view: [u8; 2],
        serial: u64,
    },
    /// 复查一个已装好的区块。
    Refresh(ChunkPos, Box<View>),
    /// 主线程卸载了它，在途的结果也不要了。
    Forget(ChunkPos),
    /// 断线、换维度：清空并暂停，直到下一次 `Spawn`。
    Clear,
}

pub(super) struct Done {
    pub(super) pos: ChunkPos,
    /// 场景操作号；加载申请就失败时为 0。
    pub(super) op: u64,
    pub(super) result: anyhow::Result<(Transfer, View)>,
}

/// 主循环一侧的句柄。丢弃即停掉任务。
pub(super) struct Fetcher {
    pub(super) ask: mpsc::UnboundedSender<Ask>,
    pub(super) done: mpsc::UnboundedReceiver<Done>,
    task: tokio::task::JoinHandle<()>,
}

impl Drop for Fetcher {
    fn drop(&mut self) {
        self.task.abort();
    }
}

pub(super) struct Inputs {
    pub(super) client: Arc<LiveClient>,
    pub(super) mode: Mode,
    pub(super) blocks: Arc<dyn BlockRegistry + Send + Sync>,
    /// 场景操作号，与主循环的阻塞读取共用。
    pub(super) ops: Arc<AtomicU64>,
    pub(super) wanted: mpsc::UnboundedReceiver<ChunkPos>,
    pub(super) pose: watch::Receiver<(u64, Option<crate::PlayerPose>)>,
}

impl Fetcher {
    pub(super) fn spawn(inputs: Inputs) -> Self {
        let (ask, asks) = mpsc::unbounded_channel();
        let (done_tx, done) = mpsc::unbounded_channel();
        let task = tokio::spawn(run(inputs, asks, done_tx));
        Self { ask, done, task }
    }
}

/// 失败后多久才再要。申请被拒多半是服务端还没收到新位置，很快再试。
fn backoff(error: &anyhow::Error) -> Duration {
    match RequestError::of(error) {
        Some(RequestError::Busy | RequestError::Timeout) => Duration::from_millis(250),
        Some(RequestError::Rejected | RequestError::StaleDimension) => Duration::from_secs(1),
        Some(RequestError::TerrainUnreadable) => Duration::from_secs(30),
        _ => Duration::from_secs(5),
    }
}

struct Job {
    client: Arc<LiveClient>,
    mode: Mode,
    blocks: Arc<dyn BlockRegistry + Send + Sync>,
    ops: Arc<AtomicU64>,
    pos: ChunkPos,
    base: Option<Box<View>>,
}

impl Job {
    fn op(&self) -> u64 {
        self.ops.fetch_add(1, Ordering::Relaxed).saturating_add(1)
    }

    async fn fetch(&self, op: u64, base: Option<&View>) -> anyhow::Result<(Transfer, View)> {
        let blocks = self.blocks.as_ref();
        self.client
            .fetch_scene(self.mode, OpId(op), self.pos, base, blocks, None)
            .await
            .map(|(_, how, view)| (how, view))
    }

    async fn run(self) -> Done {
        let pos = self.pos;
        if self.base.is_none() {
            if let Err(e) = self.client.prepare_chunk(self.mode, pos).await {
                let result = Err(e);
                return Done { pos, op: 0, result };
            }
        }
        let mut op = self.op();
        let mut result = self.fetch(op, self.base.as_deref()).await;
        let expired = |e: &anyhow::Error| RequestError::of(e) == Some(RequestError::ResyncRequired);
        if result.as_ref().is_err_and(expired) {
            // 只读请求允许换号取全量，最多一次。
            op = self.op();
            result = self.fetch(op, None).await;
        }
        Done { pos, op, result }
    }
}

async fn run(
    mut inputs: Inputs,
    mut asks: mpsc::UnboundedReceiver<Ask>,
    done: mpsc::UnboundedSender<Done>,
) {
    let mut queue = Queue::default();
    let mut jobs = JoinSet::new();
    let mut spawn_serial = 0;
    loop {
        while let Some((pos, base)) = queue.next() {
            jobs.spawn(
                Job {
                    client: inputs.client.clone(),
                    mode: inputs.mode,
                    blocks: inputs.blocks.clone(),
                    ops: inputs.ops.clone(),
                    pos,
                    base,
                }
                .run(),
            );
        }
        tokio::select! {
            // 先处理清空，免得旧结果混进新一轮。
            biased;
            ask = asks.recv() => {
                let Some(ask) = ask else { return };
                if let Ask::Spawn { serial, .. } = ask {
                    spawn_serial = serial;
                }
                if queue.handle(ask) {
                    jobs.abort_all();
                    jobs = JoinSet::new();
                }
            }
            Some(finished) = jobs.join_next(), if !jobs.is_empty() => {
                if let Ok(finished) = finished {
                    let failed = finished.result.as_ref().err().map(backoff);
                    if queue.finish(finished.pos, failed, Instant::now()) && done.send(finished).is_err() {
                        return;
                    }
                }
            }
            _ = tokio::time::sleep(LOOP_TICK) => {}
        }
        // 主线程换了落点后第一次上报位姿起，范围中心跟着玩家走。
        let (serial, pose) = *inputs.pose.borrow();
        if let Some(pose) = pose.filter(|_| serial == spawn_serial) {
            let [x, y, z] = pose.feet.map(|v| v.floor() as i32);
            queue.center = Some(BlockPos::new(x, y, z).chunk());
        }
        let now = Instant::now();
        while let Ok(pos) = inputs.wanted.try_recv() {
            queue.want(pos, now);
        }
        queue.cooling.retain(|_, t| *t > now);
        queue.recent.retain(|_, t| *t > now);
    }
}
