//! 网页下单：网关线程把请求桌订单排进队列，游戏线程在帧内执行。
//!
//! 执行走 `VoxelGame::configure_pipe` 的 `route:order:<键>:<件数>` 设置行，与游戏内窗口同一条
//! 校验和账本，网页只多了一个入口。网关线程等游戏线程的结果最多 [`WAIT`]，所以网页收到的
//! 回执就是游戏规则的真实结果。

use mw_console_gateway::{CommandSink, ConsoleCommand, Envelope, Refusal, Role, Scope};
use mw_play::VoxelGame;
use mw_world::BlockPos;
#[cfg(feature = "factory")]
use serde_json::json;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// 网关线程等游戏线程执行结果的上限。
const WAIT: Duration = Duration::from_millis(2000);
/// 排队上限，满了直接拒绝，避免网页灌满队列。
const MAX_QUEUE: usize = 32;

#[cfg_attr(not(feature = "factory"), allow(dead_code))]
struct Job {
    desk: BlockPos,
    item: String,
    qty: u32,
    reply: Sender<Result<Value, String>>,
    /// 网关线程超时放弃后置位，游戏线程不再执行，免得重试时下两次单。
    abandoned: Arc<AtomicBool>,
}

/// 游戏线程和网关线程共享的订单队列。
#[derive(Default)]
pub(super) struct Orders {
    queue: Mutex<VecDeque<Job>>,
}

impl Orders {
    /// 游戏线程每帧调用：执行排队的订单并回复等待的网关线程。
    pub(super) fn run(&self, game: &mut VoxelGame) {
        let jobs: Vec<Job> = match self.queue.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => return,
        };
        for job in jobs {
            if job.abandoned.load(Ordering::SeqCst) {
                continue;
            }
            let result = execute(game, &job);
            let _ = job.reply.send(result);
        }
    }
}

/// 请求桌订单依赖工厂包；没带工厂包的构建一律拒绝。
#[cfg(feature = "factory")]
fn execute(game: &mut VoxelGame, job: &Job) -> Result<Value, String> {
    if !game.is_route_desk(job.desk) {
        return Err("not_a_desk".to_owned());
    }
    let spec = format!("route:order:{}:{}", job.item, job.qty);
    game.configure_pipe(job.desk, &spec).map(|()| {
        json!({"desk": [job.desk.x, job.desk.y, job.desk.z], "item": job.item, "qty": job.qty})
    })
}

#[cfg(not(feature = "factory"))]
fn execute(_: &mut VoxelGame, _: &Job) -> Result<Value, String> {
    Err("not_supported".to_owned())
}

/// 单机的指令入口：只有本机玩家一个账户，队伍 1 的基地 1。
pub(super) struct OrderSink {
    pub orders: Arc<Orders>,
    pub account: u64,
}

fn valid_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 48 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

impl CommandSink for OrderSink {
    fn role(&self, account: u64, scope: Scope) -> Option<Role> {
        (account == self.account && scope.team == 1 && scope.base == 1).then_some(Role::Manage)
    }

    fn apply(&self, e: &Envelope) -> Result<Value, Refusal> {
        let refuse = |r: &str| Refusal { reason: r.into() };
        let ConsoleCommand::PlaceOrder {
            recipe, qty, desk, ..
        } = &e.cmd
        else {
            return Err(refuse("not_supported"));
        };
        let Some([x, y, z]) = *desk else {
            return Err(refuse("desk_required"));
        };
        if !valid_key(recipe) {
            return Err(refuse("bad_item"));
        }
        let (reply, wait) = channel();
        let abandoned = Arc::new(AtomicBool::new(false));
        {
            let mut q = self
                .orders
                .queue
                .lock()
                .map_err(|_| refuse("unavailable"))?;
            if q.len() >= MAX_QUEUE {
                return Err(refuse("busy"));
            }
            q.push_back(Job {
                desk: BlockPos::new(x, y, z),
                item: recipe.clone(),
                qty: *qty,
                reply,
                abandoned: abandoned.clone(),
            });
        }
        match wait.recv_timeout(WAIT) {
            Ok(Ok(v)) => Ok(v),
            Ok(Err(reason)) => Err(Refusal { reason }),
            Err(_) => {
                abandoned.store(true, Ordering::SeqCst);
                Err(refuse("timeout"))
            }
        }
    }
}
