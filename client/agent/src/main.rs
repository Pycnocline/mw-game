//! `mw-agent` 可执行入口：支持 `--script FILE.jsonl` 回放模式和探针常驻模式。
#![warn(missing_docs)]

use mw_agent::dispatch::is_agent_cmd;
use mw_agent::{handle, tool_schemas, Args, OpenOptions, Session};
use mw_telemetry::control::{Extension, Mailbox};
use mw_telemetry::probe::{default_dir, Probe};
use mw_telemetry::Telemetry;
use serde_json::{json, Value};
use std::io::{BufRead, BufReader, Write};
use std::path::Path;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

/// 默认单条命令等待主循环处理的超时时长。
const DEFAULT_TIMEOUT_MS: u64 = 60_000;
/// 空闲时主循环轮询邮箱的休眠时长。
const IDLE_SLEEP: Duration = Duration::from_millis(5);

struct AgentExt {
    mailbox: Mailbox,
}

impl Extension for AgentExt {
    fn tools(&self) -> Value {
        tool_schemas()
    }

    fn handle(&self, req: &Value) -> Option<Value> {
        let cmd = req.get("cmd").and_then(Value::as_str)?;
        if !is_agent_cmd(cmd) {
            return None;
        }
        let ms = req
            .get("timeout_ms")
            .and_then(Value::as_u64)
            .unwrap_or(DEFAULT_TIMEOUT_MS)
            .clamp(100, 600_000);
        Some(self.mailbox.ask(req.clone(), Duration::from_millis(ms)))
    }
}

fn main() -> ExitCode {
    let args = match Args::parse(std::env::args().skip(1)) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("参数错误：{e}");
            eprintln!("用法：mw-agent [--seed N] [--trial ID] [--creative] [--flat] [--world DIR] [--port P] [--script FILE.jsonl]");
            return ExitCode::FAILURE;
        }
    };
    let opts = OpenOptions {
        seed: args.seed,
        trial: args.trial.clone(),
        creative: args.creative,
        dir: args.world.clone(),
        flat: args.flat,
    };
    let mut session = match Session::open(&opts) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("开局失败：{e}");
            return ExitCode::FAILURE;
        }
    };
    if let Some(script) = &args.script {
        return run_script(&mut session, script);
    }
    run_probe(&mut session, args.port)
}

fn run_probe(session: &mut Session, port: u16) -> ExitCode {
    let hub = Telemetry::new(1024, 1024);
    let mailbox = Mailbox::new();
    let ext: Arc<dyn Extension> = Arc::new(AgentExt {
        mailbox: mailbox.clone(),
    });
    let dir = default_dir();
    let probe = match Probe::start_with(hub, port, &dir, Some(ext), "headless", true) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("启动探针失败：{e}");
            return ExitCode::FAILURE;
        }
    };
    eprintln!(
        "mw-agent 探针已监听 {}（发现目录：{}）",
        probe.addr,
        dir.display()
    );
    while !session.quit {
        let mut handled = false;
        mailbox.drain(|req| {
            handled = true;
            handle(session, req)
        });
        if !handled {
            std::thread::sleep(IDLE_SLEEP);
        }
    }
    drop(probe);
    ExitCode::SUCCESS
}

fn run_script(session: &mut Session, path: &Path) -> ExitCode {
    let file = match std::fs::File::open(path) {
        Ok(f) => f,
        Err(e) => {
            eprintln!("无法打开脚本文件 {}：{e}", path.display());
            return ExitCode::FAILURE;
        }
    };
    let reader = BufReader::new(file);
    let stdout = std::io::stdout();
    let mut out = stdout.lock();
    for (idx, line) in reader.lines().enumerate() {
        let line = match line {
            Ok(l) => l,
            Err(e) => {
                eprintln!("读取第 {} 行失败：{e}", idx + 1);
                return ExitCode::FAILURE;
            }
        };
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let reply = match serde_json::from_str::<Value>(trimmed) {
            Ok(req) => handle(session, &req),
            Err(e) => {
                json!({"ok": false, "error": format!("第 {} 行 JSON 解析失败：{e}", idx + 1)})
            }
        };
        let _ = writeln!(out, "{reply}");
        let _ = out.flush();
        if session.quit {
            break;
        }
    }
    ExitCode::SUCCESS
}
