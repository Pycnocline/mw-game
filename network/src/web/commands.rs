//! 网页指令的服务端入口：网关线程把指令排进队列，权威线程每刻取出执行。
//!
//! 网关线程只做格式转换和排队，等权威线程的回执最多 [`WAIT`]；授权、核对和落账都在权威线程，
//! 与游戏内的同类设置共用 `mw_actions::factory::run_factory_web` 与同一份交接日志。
//! 账户编号等于玩家编号，每个玩家自成一队（直到服务端有真正的队伍表）。

use super::receipt::WebReceipt;
use mw_console_gateway::{
    fingerprint, CommandSink, ConsoleCommand, Envelope, Refusal, RiskCtx, Role, Scope,
};
use mw_mod_factory::{FactoryOp, Kind};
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

/// 物品键只含字母、数字、下划线，防止拼进设置行时夹带分隔符。
fn valid_key(k: &str) -> bool {
    !k.is_empty() && k.len() <= 48 && k.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn op(kind: Kind, pos: [i32; 3], item: String) -> Action {
    Action::Op(FactoryOp {
        kind,
        pos,
        item,
        n: 1,
    })
}

/// 把网页指令转成权威线程的动作；不支持或参数不对时给出原因。
fn action_of(cmd: &ConsoleCommand) -> Result<Action, &'static str> {
    match cmd {
        ConsoleCommand::PlaceOrder {
            recipe,
            qty,
            desk: Some(desk),
            ..
        } => {
            if !valid_key(recipe) {
                return Err("bad_item");
            }
            Ok(op(
                Kind::Configure,
                *desk,
                format!("route:order:{recipe}:{qty}"),
            ))
        }
        ConsoleCommand::PlaceOrder { desk: None, .. } => Err("desk_required"),
        ConsoleCommand::SetRecipe { at, recipe } => {
            Ok(op(Kind::Choose, *at, mw_mod_factory::recipe_item(*recipe)))
        }
        ConsoleCommand::SetTarget {
            item,
            keep_at_least,
            keep_at_most,
            node,
        } => {
            let Some(node) = *node else {
                return Err("node_required");
            };
            if keep_at_most.is_some() {
                return Err("keep_at_most_unsupported");
            }
            if !valid_key(item) {
                return Err("bad_item");
            }
            let keep = u32::try_from(*keep_at_least).map_err(|_| "bad_target")?;
            Ok(Action::Target {
                node,
                item: item.clone(),
                keep,
            })
        }
        _ => Err("not_supported"),
    }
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(cmd: &str) -> ConsoleCommand {
        let text = format!(
            r#"{{"account":7,"device":1,"op":1,"scope":{{"team":7,"base":1}},"cmd":{cmd}}}"#
        );
        Envelope::from_json(&text).unwrap().cmd
    }

    #[test]
    fn commands_become_the_same_setting_lines_as_in_game() {
        let order = parse(
            r#"{"type":"PlaceOrder","recipe":"copper_dust","qty":4,"deadline_ms":null,"desk":[2,1,3]}"#,
        );
        let Ok(Action::Op(o)) = action_of(&order) else {
            panic!("order")
        };
        assert_eq!(
            (o.kind, o.pos, o.item.as_str()),
            (Kind::Configure, [2, 1, 3], "route:order:copper_dust:4")
        );
        let pick = parse(r#"{"type":"SetRecipe","at":[1,2,3],"recipe":5}"#);
        let Ok(Action::Op(o)) = action_of(&pick) else {
            panic!("recipe")
        };
        assert_eq!((o.kind, o.item.as_str()), (Kind::Choose, "recipe:5"));
        let auto = parse(r#"{"type":"SetRecipe","at":[1,2,3],"recipe":null}"#);
        let Ok(Action::Op(o)) = action_of(&auto) else {
            panic!("auto")
        };
        assert_eq!(o.item, "recipe:auto");
    }

    #[test]
    fn bad_keys_and_missing_coordinates_are_refused_before_queueing() {
        let inject = parse(
            r#"{"type":"PlaceOrder","recipe":"a:b","qty":4,"deadline_ms":null,"desk":[2,1,3]}"#,
        );
        assert_eq!(action_of(&inject).err(), Some("bad_item"));
        let nowhere = parse(r#"{"type":"PlaceOrder","recipe":"a","qty":4,"deadline_ms":null}"#);
        assert_eq!(action_of(&nowhere).err(), Some("desk_required"));
        let max = parse(
            r#"{"type":"SetTarget","item":"a","keep_at_least":1,"keep_at_most":3,"node":[1,1,1]}"#,
        );
        assert_eq!(action_of(&max).err(), Some("keep_at_most_unsupported"));
        assert_eq!(
            action_of(&parse(r#"{"type":"PostMessage","text":"x"}"#)).err(),
            Some("not_supported")
        );
    }

    #[test]
    fn only_the_players_own_team_is_in_scope() {
        let sink = WebSink {
            ops: Arc::new(WebOps::default()),
        };
        assert_eq!(sink.role(7, Scope { team: 7, base: 1 }), Some(Role::Manage));
        assert_eq!(sink.role(7, Scope { team: 8, base: 1 }), None);
    }
}
