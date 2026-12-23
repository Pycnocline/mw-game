//! 网页指令的服务端入口：网关线程把指令排进队列，权威线程每刻取出执行。
//!
//! 网关线程只做格式转换和排队，等权威线程的回执最多 [`WAIT`]；授权、核对和落账都在权威线程，
//! 与游戏内的同类设置共用 `mw_actions::factory::run_factory_web` 与同一份交接日志。
//! 账户编号等于玩家编号，每个玩家自成一队（直到服务端有真正的队伍表）。

use super::commands_map::action_of;
use super::receipt::WebReceipt;
use mw_console_gateway::{
    fingerprint, CommandSink, ConsoleCommand, Envelope, Refusal, RiskCtx, Role, Scope,
};
use mw_mod_factory::FactoryOp;
use mw_vault_host::VaultOp;
use serde_json::Value;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// 网关线程等权威线程执行结果的上限。
const WAIT: Duration = Duration::from_millis(3000);
/// 排队上限，满了直接拒绝。
const MAX_QUEUE: usize = 64;

/// 权威线程要做的一件事。
pub enum Action {
    /// 一条工厂域设置。
    Op(FactoryOp),
    /// 把调度节点上某物品的维持目标换成 `keep`。
    Target {
        /// 调度节点坐标。
        node: [i32; 3],
        /// 物品键。
        item: String,
        /// 目标件数。
        keep: u32,
    },
    /// 库网终端上的下单、撤单或保持库存。
    Vault {
        /// 终端坐标。
        pos: [i32; 3],
        /// 与游戏内终端同一种操作。
        op: VaultOp,
    },
}

/// 排队的一项。
pub struct Job {
    /// 以谁的身份执行。
    pub player: u64,
    /// 做什么。
    pub action: Action,
    /// 执行结果；错误是给网页的简短原因。
    pub reply: Sender<Result<Value, String>>,
    /// 设备号、操作号和内容摘要；执行成功时随结果写进日志。
    pub id: (u32, u64, u64),
    /// 谁拿走了这一项，见 [`Claim`]。
    pub claim: Arc<Claim>,
}

impl Job {
    /// 带上结果的日志回执。
    pub fn receipt(&self, result: Value) -> WebReceipt {
        let (device, op, hash) = self.id;
        WebReceipt {
            device,
            op,
            hash,
            result,
        }
    }
}

/// 一项只能被一方拿走：权威线程开始执行，或网关线程超时放弃。
/// 这样超时的回复一定没有执行，执行了的一定不回超时，重试不会做两次。
#[derive(Default)]
pub struct Claim(AtomicU8);

impl Claim {
    const RUNNING: u8 = 1;
    const ABANDONED: u8 = 2;

    fn take(&self, by: u8) -> bool {
        self.0
            .compare_exchange(0, by, Ordering::SeqCst, Ordering::SeqCst)
            .is_ok()
    }

    /// 权威线程执行前调用；返回 `false` 时不要执行。
    pub fn start(&self) -> bool {
        self.take(Self::RUNNING)
    }

    /// 网关线程超时时调用；返回 `false` 表示已经在执行，应继续等结果。
    fn abandon(&self) -> bool {
        self.take(Self::ABANDONED)
    }
}

/// 网关线程与权威线程之间的队列。
#[derive(Default)]
pub struct WebOps {
    queue: Mutex<VecDeque<Job>>,
    /// 日志里的回执都交还网关之后才接指令。
    ready: AtomicBool,
}

impl WebOps {
    /// 权威线程取走全部排队的项。
    pub fn take(&self) -> Vec<Job> {
        self.queue
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default()
    }

    /// 重启恢复完成，开始接指令。
    pub fn open(&self) {
        self.ready.store(true, Ordering::SeqCst);
    }

    fn push(&self, job: Job) -> Result<(), &'static str> {
        if !self.ready.load(Ordering::SeqCst) {
            return Err("starting");
        }
        let mut q = self.queue.lock().map_err(|_| "unavailable")?;
        if q.len() >= MAX_QUEUE {
            return Err("busy");
        }
        q.push_back(job);
        Ok(())
    }
}

/// 给网关用的指令入口。
pub struct WebSink {
    pub(super) ops: Arc<WebOps>,
}

impl CommandSink for WebSink {
    /// 授权在权威线程按 `web` 权限和区块写权限核对；这里只确认指令范围是发令者自己的队伍。
    fn role(&self, account: u64, scope: Scope) -> Option<Role> {
        (u64::from(scope.team) == account && scope.base == 1).then_some(Role::Manage)
    }

    /// 维持目标低于库存时会自动下单，一律要求确认。
    fn risk_ctx(&self, e: &Envelope) -> RiskCtx {
        RiskCtx {
            target_triggers_orders: matches!(e.cmd, ConsoleCommand::SetTarget { .. }),
            ..RiskCtx::default()
        }
    }

    fn apply(&self, e: &Envelope) -> Result<Value, Refusal> {
        let refuse = |r: &str| Refusal { reason: r.into() };
        let action = action_of(&e.cmd).map_err(refuse)?;
        let (reply, wait) = channel();
        let claim = Arc::new(Claim::default());
        self.ops
            .push(Job {
                player: e.account,
                action,
                reply,
                id: (e.device, e.op, fingerprint(e)),
                claim: claim.clone(),
            })
            .map_err(refuse)?;
        let answer = match wait.recv_timeout(WAIT) {
            Ok(a) => Some(a),
            Err(_) if claim.abandon() => None,
            // 权威线程已经在做了，等它做完。
            Err(_) => wait.recv().ok(),
        };
        match answer {
            Some(Ok(v)) => Ok(v),
            Some(Err(reason)) => Err(Refusal { reason }),
            None => Err(refuse("timeout")),
        }
    }
}
