//! 独立服务端（`mw-network`）子进程启动、就绪探测与优雅停止辅助。

use crate::process::wait_or_kill;
use serde_json::{json, Value};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

const SERVER_WAIT_SECS: u64 = 60;
const SERVER_STOP_GRACE_MS: u64 = 5_000;

/// 一个由 `mw-mcp` 管理的独立服务端进程。
pub struct ManagedServer {
    /// 服务端运行目录（存放 `stop` 文件、自动生成时的 `server.txt` 与 `world/`）。
    pub dir: PathBuf,
    /// 监听地址 `127.0.0.1:<port>`。
    pub addr: String,
    /// 停止标记文件路径。
    pub stop_file: PathBuf,
    /// 关联的世界目录（若指定）。
    pub world: Option<PathBuf>,
    /// 是否由 `mw-mcp` 创建临时目录（退出时清理）。
    pub temp_dir: bool,
    pub child: Child,
}

/// 分配一个本机可用端口或使用显式传入的端口。
pub fn pick_listen_addr(args: &Value) -> Result<String, String> {
    if let Some(port) = args.get("port").and_then(Value::as_u64) {
        if port == 0 || port > u16::MAX as u64 {
            return Err("port 必须在 1..=65535 之间".into());
        }
        return Ok(format!("127.0.0.1:{port}"));
    }
    let listener = TcpListener::bind("127.0.0.1:0").map_err(|e| format!("分配端口失败：{e}"))?;
    let addr = listener
        .local_addr()
        .map_err(|e| format!("读取本地端口失败：{e}"))?;
    Ok(addr.to_string())
}

/// 构造 `mw-network` 启动参数与可选 `server.txt` 文本（纯函数便于单测）。
pub fn build_server_plan(
    dir: &Path,
    addr: &str,
    stop_file: &Path,
    args: &Value,
) -> (Vec<String>, Option<String>) {
    let invite = args.get("invite").and_then(Value::as_str);
    let admin = args.get("admin").and_then(Value::as_str);
    if let Some(world) = args.get("world").and_then(Value::as_str) {
        let mut argv = vec![
            "host".into(),
            world.into(),
            "--listen".into(),
            addr.into(),
            "--portmap".into(),
            "off".into(),
            "--stop-file".into(),
            stop_file.to_string_lossy().into_owned(),
        ];
        if let Some(code) = invite {
            argv.extend(["--invite".into(), code.into()]);
        }
        if let Some(name) = admin {
            argv.extend(["--admin".into(), name.into()]);
        }
        if let Some(view) = args.get("view").and_then(Value::as_u64) {
            argv.extend(["--view".into(), view.to_string()]);
        }
        (argv, None)
    } else {
        let mut cfg = format!("listen = {addr}\nportmap = off\nbackup_minutes = 0\n");
        if let Some(code) = invite {
            cfg.push_str(&format!("invite = {code}\n"));
        }
        if let Some(name) = admin {
            cfg.push_str(&format!("admin = {name}\n"));
        }
        let argv = vec!["start".into(), dir.to_string_lossy().into_owned()];
        (argv, Some(cfg))
    }
}

/// 按环境变量、`mw-mcp` 同目录、`network/target/{release,debug}` 查找 `mw-network`。
pub fn resolve_server_binary(
    env_override: Option<&Path>,
    exe_dir: Option<&Path>,
    cwd: &Path,
    exe_suffix: &str,
) -> Option<PathBuf> {
    let filename = format!("mw-network{exe_suffix}");
    let mut candidates = Vec::new();
    if let Some(p) = env_override {
        candidates.push(p.to_path_buf());
    }
    if let Some(dir) = exe_dir {
        candidates.push(dir.join(&filename));
    }
    candidates.push(cwd.join("network/target/release").join(&filename));
    candidates.push(cwd.join("network/target/debug").join(&filename));
    candidates.into_iter().find(|p| p.is_file())
}

fn find_server_binary() -> Result<PathBuf, String> {
    let env_override = std::env::var_os("MW_SERVER_BIN")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from);
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf));
    let cwd = std::env::current_dir().map_err(|e| format!("获取当前目录失败：{e}"))?;
    let suffix = if cfg!(windows) { ".exe" } else { "" };
    resolve_server_binary(env_override.as_deref(), exe_dir.as_deref(), &cwd, suffix).ok_or_else(
        || {
            "找不到 server 可执行文件：已检查环境变量 MW_SERVER_BIN、mw-mcp 同目录、network/target/{release,debug}".into()
        },
    )
}

/// 启动 `mw-network` 并等待监听端口可连接。
pub fn launch_server(dir: PathBuf, args: &Value) -> Result<(ManagedServer, Value), String> {
    let bin = find_server_binary()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建服务端目录失败：{e}"))?;
    let addr = pick_listen_addr(args)?;
    let stop_file = dir.join("stop");
    let _ = std::fs::remove_file(&stop_file);
    let (argv, cfg_text) = build_server_plan(&dir, &addr, &stop_file, args);
    if let Some(text) = cfg_text {
        std::fs::write(dir.join("server.txt"), text)
            .map_err(|e| format!("写入 server.txt 失败：{e}"))?;
    }
    let mut cmd = Command::new(&bin);
    cmd.args(&argv)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if let Some(extra) = args.get("args").and_then(Value::as_array) {
        for item in extra.iter().filter_map(Value::as_str) {
            cmd.arg(item);
        }
    }
    if let Some(envs) = args.get("env").and_then(Value::as_object) {
        for (k, v) in envs {
            if let Some(val) = v.as_str() {
                cmd.env(k, val);
            }
        }
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("启动 {} 失败：{e}", bin.display()))?;
    if let Err(e) = wait_for_tcp(&addr, &mut child, Duration::from_secs(SERVER_WAIT_SECS)) {
        let _ = child.kill();
        let _ = child.wait();
        let _ = std::fs::remove_dir_all(&dir);
        return Err(e);
    }
    let pid = child.id();
    let world = args
        .get("world")
        .and_then(Value::as_str)
        .map(PathBuf::from)
        .or_else(|| {
            let auto_world = dir.join("world");
            auto_world.join("world.txt").is_file().then_some(auto_world)
        });
    let info = json!({
        "ok": true,
        "target": "server",
        "dir": dir,
        "pid": pid,
        "addr": addr,
        "world": world,
    });
    let managed = ManagedServer {
        dir,
        addr,
        stop_file,
        world,
        temp_dir: true,
        child,
    };
    Ok((managed, info))
}

/// 优雅停止服务端（写入 stop 文件，超时则强制结束）。
pub fn stop_server(mut server: ManagedServer, grace_ms: u64) -> bool {
    let _ = std::fs::write(&server.stop_file, "stop\n");
    let killed = wait_or_kill(&mut server.child, Duration::from_millis(grace_ms));
    if server.temp_dir {
        let _ = std::fs::remove_dir_all(&server.dir);
    }
    killed
}

pub fn stop_server_default(server: ManagedServer) -> bool {
    stop_server(server, SERVER_STOP_GRACE_MS)
}

/// 在列表视图中追加所有受管服务端条目。
pub fn append_target_rows(servers: &[ManagedServer], rows: &mut Vec<Value>) {
    for s in servers {
        rows.push(json!({
            "dir": s.dir, "kind": "server", "pid": s.child.id(),
            "addr": s.addr, "world": s.world, "control": false,
            "online": true, "managed": true, "current": false,
        }));
    }
}

/// 尝试从服务端列表中停止匹配目标（`"server"` 或目录路径）。
pub fn try_stop(
    servers: &mut Vec<ManagedServer>,
    spec: Option<&str>,
) -> Option<Result<Value, String>> {
    let srv = if spec == Some("server") {
        servers.pop()?
    } else {
        let p = Path::new(spec?);
        let pos = servers.iter().position(|s| s.dir == p)?;
        servers.remove(pos)
    };
    let dir = srv.dir.clone();
    let killed = stop_server_default(srv);
    Some(Ok(json!({"ok": true, "stopped": dir, "killed": killed})))
}

/// 清理已退出服务端或关闭全部受管服务端。
pub fn prune_exited(servers: &mut Vec<ManagedServer>) {
    servers.retain_mut(|s| matches!(s.child.try_wait(), Ok(None)));
}

pub fn launch_server_temp(counter: u64, args: &Value) -> Result<(ManagedServer, Value), String> {
    let dir = std::env::temp_dir()
        .join("mw-probe")
        .join(format!("server-{}-{counter}", std::process::id()));
    launch_server(dir, args)
}

pub fn shutdown_all(servers: &mut Vec<ManagedServer>) {
    for srv in std::mem::take(servers) {
        stop_server(srv, 1_500);
    }
}

fn wait_for_tcp(addr: &str, child: &mut Child, timeout: Duration) -> Result<(), String> {
    let parsed: SocketAddr = addr
        .parse()
        .map_err(|e| format!("非法监听地址 {addr}：{e}"))?;
    let deadline = Instant::now() + timeout;
    loop {
        if TcpStream::connect_timeout(&parsed, Duration::from_millis(200)).is_ok() {
            return Ok(());
        }
        if let Ok(Some(status)) = child.try_wait() {
            return Err(format!(
                "服务端进程提前退出（状态 {status}），未监听 {addr}"
            ));
        }
        if Instant::now() >= deadline {
            return Err(format!(
                "等待 {} 秒仍无法连接服务端 {addr}",
                timeout.as_secs()
            ));
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}
