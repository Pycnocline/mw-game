//! 探针扩展接口与跨线程命令邮箱。
//!
//! 只读探针默认不注册任何扩展，保持原有只读边界。需要开放代理控制的宿主
//! （如桌面 `--agent` 或无头 `mw-agent`）实现 [`Extension`] 并经
//! [`crate::probe::Probe::start_with`] 传入。宿主通常在 [`Extension::handle`] 里
//! 调用 [`Mailbox::ask`]，再在主线程每帧或每轮调用 [`Mailbox::drain`] 执行命令。

use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{mpsc, Arc, Mutex};
use std::time::Duration;

/// 探针扩展：向探针登记额外的工具描述和命令处理器。
pub trait Extension: Send + Sync {
    /// 返回工具描述的 JSON 数组。
    ///
    /// 每项形如 `{"name":"agent.state","title":"…","description":"…","inputSchema":{…},"readOnly":bool,"timeout_ms":可选}`。
    fn tools(&self) -> Value;

    /// 处理一条请求；不认识的命令返回 `None`，由探针继续回落到“未知命令”。
    fn handle(&self, req: &Value) -> Option<Value>;
}

struct Pending {
    req: Value,
    reply: mpsc::Sender<Value>,
    cancelled: Arc<AtomicBool>,
}

/// 跨线程请求邮箱：探针线程阻塞投递，宿主主线程非阻塞取出并执行。
#[derive(Clone, Default)]
pub struct Mailbox {
    queue: Arc<Mutex<VecDeque<Pending>>>,
}

impl Mailbox {
    /// 创建一个空的命令邮箱。
    pub fn new() -> Self {
        Self::default()
    }

    /// 探针线程调用：把请求投入邮箱并阻塞等待主线程应答。
    ///
    /// 超时后标记请求取消并返回失败 JSON：`{"ok":false,"error":"游戏主循环在 N 秒内没有处理这条命令"}`。
    pub fn ask(&self, req: Value, timeout: Duration) -> Value {
        let (tx, rx) = mpsc::channel();
        let cancelled = Arc::new(AtomicBool::new(false));
        {
            let Ok(mut q) = self.queue.lock() else {
                return json!({"ok": false, "error": "命令邮箱锁已损坏"});
            };
            q.push_back(Pending {
                req,
                reply: tx,
                cancelled: cancelled.clone(),
            });
        }
        match rx.recv_timeout(timeout) {
            Ok(reply) => reply,
            Err(mpsc::RecvTimeoutError::Timeout) => {
                cancelled.store(true, Ordering::Release);
                let secs = if timeout.subsec_nanos() == 0 {
                    timeout.as_secs().to_string()
                } else {
                    format!("{:.1}", timeout.as_secs_f64())
                };
                json!({"ok": false, "error": format!("游戏主循环在 {secs} 秒内没有处理这条命令")})
            }
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                json!({"ok": false, "error": "游戏主循环已停止，命令未处理"})
            }
        }
    }

    /// 宿主主线程每帧或每轮调用：非阻塞地取出并处理当前排队的命令。
    ///
    /// 回调在锁外执行，避免回调内查询 [`Mailbox::pending`] 或投递产生死锁。
    /// 已超时的请求会被跳过，不会再驱动主循环执行过期动作。
    pub fn drain(&self, mut f: impl FnMut(&Value) -> Value) {
        let items: Vec<Pending> = match self.queue.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => return,
        };
        for item in items {
            if item.cancelled.load(Ordering::Acquire) {
                continue;
            }
            let reply = f(&item.req);
            let _ = item.reply.send(reply);
        }
    }

    /// 返回当前尚未取消的排队命令数量。
    pub fn pending(&self) -> usize {
        self.queue.lock().map_or(0, |q| {
            q.iter()
                .filter(|p| !p.cancelled.load(Ordering::Acquire))
                .count()
        })
    }
}

/// 从扩展的 `tools()` 描述里提取命令名列表，用于“未知命令”提示。
pub(crate) fn ext_command_names(ext: Option<&dyn Extension>) -> Vec<String> {
    let Some(ext) = ext else {
        return Vec::new();
    };
    ext.tools()
        .as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|t| t.get("name").and_then(Value::as_str).map(String::from))
                .collect()
        })
        .unwrap_or_default()
}

/// 构造“未知命令”应答，列出内置命令和扩展命令名。
pub(crate) fn unknown_reply(cmd: &str, builtins: &[&str], ext: Option<&dyn Extension>) -> Value {
    let mut commands: Vec<String> = builtins.iter().map(|s| (*s).to_string()).collect();
    commands.extend(ext_command_names(ext));
    json!({"ok": false, "error": format!("未知命令 {cmd:?}"), "commands": commands})
}

/// 生成随机令牌并写出 `endpoint.json`（仅当前用户可读）。
pub(crate) fn write_endpoint(
    dir: &std::path::Path,
    addr: std::net::SocketAddr,
    kind: &str,
    control: bool,
) -> std::io::Result<(std::path::PathBuf, String)> {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    let mut h = RandomState::new().build_hasher();
    h.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos()),
    );
    h.write_u32(std::process::id());
    let token = format!("{:016x}", h.finish());
    std::fs::create_dir_all(dir)?;
    let file = dir.join("endpoint.json");
    let body = json!({
        "addr": addr.to_string(),
        "token": token,
        "pid": std::process::id(),
        "kind": kind,
        "control": control,
    });
    std::fs::write(&file, serde_json::to_vec_pretty(&body)?)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o600))?;
    }
    Ok((file, token))
}
