//! 子进程生命周期管理与当前目标跟踪。
//!
//! 为每个实例分配独立的临时探针目录、启动并等待 `endpoint.json` 就绪、优雅退出并在
//! `mw-mcp` 退出时清理自己拉起的子进程。当前目标保存在进程内状态中，不修改环境变量。

use crate::agent::{fetch_host_tools, AgentTool};
use crate::process::{
    build_command, find_binary, wait_for_agent_ready, wait_for_endpoint, wait_or_kill,
};
use crate::server::{self, ManagedServer};
use mw_telemetry::client;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::process::Child;
use std::time::Duration;

const LAUNCH_WAIT_SECS: u64 = 90;
const STOP_GRACE_MS: u64 = 3_000;

/// 由 `mw-mcp` 管理的子进程目标。
pub struct ManagedTarget {
    /// 独立探针发现目录。
    pub dir: PathBuf,
    /// 目标类型（`headless` 或 `desktop`）。
    pub kind: String,
    child: Child,
}

/// 进程内目标与子进程管理器。
#[derive(Default)]
pub struct Manager {
    targets: Vec<ManagedTarget>,
    servers: Vec<ManagedServer>,
    current: Option<PathBuf>,
    counter: u64,
    cached_tools: Vec<AgentTool>,
    cached_for: Option<PathBuf>,
}

impl Manager {
    /// 创建空的管理器。
    pub fn new() -> Self {
        Self::default()
    }

    /// 返回当前显式选中的探针目录（未选中时为 `None`）。
    pub fn current_dir(&self) -> Option<&Path> {
        self.current.as_deref()
    }

    /// 返回工具调用应连接的探针目录：优先当前选中，否则看默认探针目录是否已有发现文件。
    pub fn active_dir(&self) -> Option<PathBuf> {
        if let Some(dir) = &self.current {
            return Some(dir.clone());
        }
        let default = mw_telemetry::probe::default_dir();
        default.join("endpoint.json").is_file().then_some(default)
    }

    /// 查询当前在线目标的动态代理工具并刷新缓存。
    pub fn dynamic_tools(&mut self) -> Vec<AgentTool> {
        let Some(dir) = self.active_dir() else {
            self.cached_tools.clear();
            self.cached_for = None;
            return Vec::new();
        };
        match fetch_host_tools(&dir) {
            Ok(tools) => {
                self.cached_tools = tools.clone();
                self.cached_for = Some(dir);
                tools
            }
            Err(_) => {
                self.cached_tools.clear();
                self.cached_for = None;
                Vec::new()
            }
        }
    }

    /// 在缓存里查找动态工具；若未命中则尝试刷新一次。
    pub fn lookup_agent_tool(&mut self, mcp_name: &str) -> Option<AgentTool> {
        let dir = self.active_dir()?;
        if self.cached_for.as_deref() != Some(dir.as_path()) {
            self.dynamic_tools();
        }
        if let Some(found) = self.cached_tools.iter().find(|t| t.mcp_name == mcp_name) {
            return Some(found.clone());
        }
        self.dynamic_tools();
        self.cached_tools
            .iter()
            .find(|t| t.mcp_name == mcp_name)
            .cloned()
    }

    /// 启动无头、桌面代理实例或独立服务端，等待就绪。
    pub fn launch(&mut self, args: &Value) -> Result<Value, String> {
        let kind = args["target"]
            .as_str()
            .ok_or("缺少 target 参数（headless、desktop 或 server）")?;
        if kind == "server" {
            self.counter += 1;
            let (srv, info) = server::launch_server_temp(self.counter, args)?;
            self.servers.push(srv);
            return Ok(info);
        }
        let bin = find_binary(kind)?;
        self.counter += 1;
        let dir = std::env::temp_dir().join("mw-probe").join(format!(
            "agent-{}-{}",
            std::process::id(),
            self.counter
        ));
        std::fs::create_dir_all(&dir).map_err(|e| format!("创建探针目录失败：{e}"))?;
        let mut child = build_command(&bin, kind, &dir, args)
            .spawn()
            .map_err(|e| format!("启动 {} 失败：{e}", bin.display()))?;
        let ep = match wait_for_endpoint(&dir, &mut child, Duration::from_secs(LAUNCH_WAIT_SECS))
            .and_then(|ep| {
                wait_for_agent_ready(
                    &dir,
                    kind,
                    &mut child,
                    Duration::from_secs(LAUNCH_WAIT_SECS),
                )
                .map(|()| ep)
            }) {
            Ok(ep) => ep,
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = std::fs::remove_dir_all(&dir);
                return Err(e);
            }
        };
        let pid = child.id();
        self.targets.push(ManagedTarget {
            dir: dir.clone(),
            kind: kind.to_string(),
            child,
        });
        self.current = Some(dir.clone());
        let tool_names: Vec<String> = self
            .dynamic_tools()
            .into_iter()
            .map(|t| t.mcp_name)
            .collect();
        Ok(json!({
            "ok": true,
            "target": kind,
            "dir": dir,
            "pid": pid,
            "addr": ep.addr,
            "kind": ep.kind,
            "control": ep.control,
            "tools": tool_names,
        }))
    }

    /// 列出已启动和默认目录里发现的目标。
    pub fn list_targets(&mut self) -> Value {
        self.prune_exited();
        let active = self.active_dir();
        let mut rows = Vec::new();
        for t in &self.targets {
            let ep = client::discover_at(&t.dir).ok();
            rows.push(json!({
                "dir": t.dir,
                "kind": ep.as_ref().and_then(|e| e.kind.clone()).unwrap_or_else(|| t.kind.clone()),
                "pid": t.child.id(),
                "addr": ep.as_ref().map(|e| e.addr.as_str()),
                "control": ep.as_ref().is_some_and(|e| e.control),
                "online": ep.is_some(),
                "managed": true,
                "current": active.as_deref() == Some(t.dir.as_path()),
            }));
        }
        server::append_target_rows(&self.servers, &mut rows);
        let default = mw_telemetry::probe::default_dir();
        if !self.targets.iter().any(|t| t.dir == default) {
            if let Ok(ep) = client::discover_at(&default) {
                rows.push(json!({
                    "dir": default,
                    "kind": ep.kind,
                    "pid": ep.pid,
                    "addr": ep.addr,
                    "control": ep.control,
                    "online": true,
                    "managed": false,
                    "current": active.as_deref() == Some(default.as_path()),
                }));
            }
        }
        json!({"ok": true, "current": active, "targets": rows})
    }

    /// 切换当前目标目录。
    pub fn select(&mut self, args: &Value) -> Result<Value, String> {
        let raw = args["dir"].as_str().ok_or("缺少 dir 参数")?;
        let dir = PathBuf::from(raw);
        let ep = client::discover_at(&dir)?;
        self.current = Some(dir.clone());
        let tool_names: Vec<String> = self
            .dynamic_tools()
            .into_iter()
            .map(|t| t.mcp_name)
            .collect();
        Ok(json!({
            "ok": true,
            "dir": dir,
            "addr": ep.addr,
            "kind": ep.kind,
            "pid": ep.pid,
            "control": ep.control,
            "tools": tool_names,
        }))
    }

    /// 停止目标进程：先发 `agent.quit`，等待片刻后仍未退出再强制结束。
    pub fn stop(&mut self, args: &Value) -> Result<Value, String> {
        self.prune_exited();
        let spec = args.get("target").and_then(Value::as_str);
        if let Some(res) = server::try_stop(&mut self.servers, spec) {
            return res;
        }
        let dir = self.resolve_stop_target(spec)?;
        let quit_reply =
            client::ask_at(&dir, json!({"cmd": "agent.quit"}), Duration::from_secs(5)).ok();
        let mut killed = false;
        if let Some(pos) = self.targets.iter().position(|t| t.dir == dir) {
            let mut target = self.targets.remove(pos);
            killed = wait_or_kill(&mut target.child, Duration::from_millis(STOP_GRACE_MS));
        }
        if self.current.as_deref() == Some(dir.as_path()) {
            self.current = None;
            self.cached_tools.clear();
            self.cached_for = None;
        }
        Ok(json!({"ok": true, "stopped": dir, "quit_reply": quit_reply, "killed": killed}))
    }

    /// 结束所有由本进程拉起的子进程，在 stdin 关闭或对象析构时调用。
    pub fn shutdown_all(&mut self) {
        let targets = std::mem::take(&mut self.targets);
        for mut target in targets {
            let _ = client::ask_at(
                &target.dir,
                json!({"cmd": "agent.quit"}),
                Duration::from_millis(800),
            );
            wait_or_kill(&mut target.child, Duration::from_millis(1_500));
        }
        server::shutdown_all(&mut self.servers);
        self.current = None;
        self.cached_tools.clear();
        self.cached_for = None;
    }

    fn prune_exited(&mut self) {
        self.targets
            .retain_mut(|t| matches!(t.child.try_wait(), Ok(None)));
        server::prune_exited(&mut self.servers);
    }

    fn resolve_stop_target(&self, spec: Option<&str>) -> Result<PathBuf, String> {
        match spec {
            None | Some("current") => self
                .current
                .clone()
                .or_else(|| self.targets.last().map(|t| t.dir.clone()))
                .ok_or_else(|| "当前没有可停止的目标".into()),
            Some(s) => {
                let p = PathBuf::from(s);
                if self.targets.iter().any(|t| t.dir == p) || p.join("endpoint.json").is_file() {
                    return Ok(p);
                }
                let by_kind: Vec<&ManagedTarget> =
                    self.targets.iter().filter(|t| t.kind == s).collect();
                match by_kind.as_slice() {
                    [one] => Ok(one.dir.clone()),
                    [] => Err(format!("找不到目标 {s}")),
                    _ => Err(format!("存在多个 {s} 目标，请改用探针目录路径指定")),
                }
            }
        }
    }
}

impl Drop for Manager {
    fn drop(&mut self) {
        self.shutdown_all();
    }
}
