//! 实时服务端黑盒端到端验收：`init-demo`、双协议探测与错指纹拒绝、场景读取、幂等放置、
//! `--stop-file` 与 Unix `SIGTERM` 优雅停机、`logs/server.log` 检查及跨重启持久化验证。

use anyhow::{ensure, Result};
use std::fs;
use std::io::{BufRead, BufReader};
use std::path::Path;
use std::process::{Child, Command, Stdio};

const BIN: &str = env!("CARGO_BIN_EXE_mw-network");
#[allow(dead_code)]
mod support;
const WRONG_PIN: &str = "0000000000000000000000000000000000000000000000000000000000000000";

struct Guard(Option<Child>);
impl Drop for Guard {
    fn drop(&mut self) {
        if let Some(mut child) = self.0.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

fn spawn_live(
    demo_dir: &Path,
    log_dir: &Path,
    stop_file: &Path,
) -> Result<(Guard, String, String)> {
    let mut child = Command::new(BIN)
        .env("MW_LOG_DIR", log_dir)
        .args(["live", "127.0.0.1:0", "auto"])
        .arg(demo_dir.join("id"))
        .arg("--world")
        .arg(demo_dir.join("save"))
        .arg("--access")
        .arg(demo_dir.join("access"))
        .arg("--stop-file")
        .arg(stop_file)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let stdout = child.stdout.take().expect("piped stdout");
    let mut ready = String::new();
    BufReader::new(stdout).read_line(&mut ready)?;
    let parts: Vec<_> = ready.split_ascii_whitespace().collect();
    ensure!(
        parts.len() == 7
            && parts[0] == "READY"
            && parts[5] == "THREADS"
            && parts[3] == "SPKI-SHA256",
        "unexpected READY line: {ready:?}"
    );
    Ok((Guard(Some(child)), parts[1].into(), parts[4].into()))
}

fn run_ok(args: &[&str], work: &Path) -> Result<String> {
    let out = Command::new(BIN).current_dir(work).args(args).output()?;
    ensure!(
        out.status.success(),
        "command {:?} failed: {}",
        args,
        String::from_utf8_lossy(&out.stderr)
    );
    Ok(String::from_utf8(out.stdout)?)
}

fn init_demo(demo_dir: &Path) -> Result<String> {
    let out = Command::new(BIN).arg("init-demo").arg(demo_dir).output()?;
    ensure!(
        out.status.success(),
        "init-demo failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8(out.stdout)?;
    let parts: Vec<_> = text.split_ascii_whitespace().collect();
    ensure!(
        parts.len() == 3 && parts[0] == "DEMO" && parts[1] == "SPKI-SHA256",
        "unexpected DEMO output: {text:?}"
    );
    for rel in ["save", "id", "ticket", "access", "names"] {
        ensure!(demo_dir.join(rel).try_exists()?, "missing {rel}");
    }
    support::allow_give(demo_dir)?;
    Ok(parts[2].into())
}

fn stock(demo_dir: &Path, addr: &str, pin: &str) -> Result<()> {
    support::stock(addr, pin, &fs::read(demo_dir.join("ticket"))?)
}

#[test]
fn live_e2e_probe_scene_place_stop_file_restart_and_logs() -> Result<()> {
    let work = tempfile::tempdir()?;
    let demo = work.path().join("demo");
    let logs = work.path().join("logs");
    let stop = work.path().join("stop.flag");
    let demo_pin = init_demo(&demo)?;

    // 第一轮启动：探测、错指纹拒绝、场景、幂等放置、优雅停机。
    let (mut g1, addr1, pin1) = spawn_live(&demo, &logs, &stop)?;
    assert_eq!(pin1, demo_pin);
    stock(&demo, &addr1, &pin1)?;

    let pong_q = run_ok(
        &["probe", &addr1, "quic", "p1", "--pin", &pin1],
        work.path(),
    )?;
    assert_eq!(pong_q.trim(), "PONG Quic");
    let pong_t = run_ok(&["probe", &addr1, "tcp", "p1", "--pin", &pin1], work.path())?;
    assert_eq!(pong_t.trim(), "PONG Tcp");

    let bad = Command::new(BIN)
        .current_dir(work.path())
        .args(["probe", &addr1, "quic", "bad", "--pin", WRONG_PIN])
        .output()?;
    assert!(!bad.status.success(), "wrong pin must be rejected");

    let s1 = run_ok(
        &[
            "scene",
            &addr1,
            "tcp",
            "p1",
            "--pin",
            &pin1,
            "--table",
            "demo/names",
            "--ticket",
            "demo/ticket",
            "1",
            "0",
            "0",
            "0",
        ],
        work.path(),
    )?;
    assert!(s1.contains("blocks=1"), "{s1}");

    let p1 = run_ok(
        &[
            "place",
            &addr1,
            "quic",
            "p1",
            "--pin",
            &pin1,
            "--ticket",
            "demo/ticket",
            "10",
            "2",
            "3",
            "4",
            "base:stone",
        ],
        work.path(),
    )?;
    assert!(p1.contains("placements=1"), "{p1}");

    let p1_dup = run_ok(
        &[
            "place",
            &addr1,
            "tcp",
            "p1",
            "--pin",
            &pin1,
            "--ticket",
            "demo/ticket",
            "10",
            "2",
            "3",
            "4",
            "base:stone",
        ],
        work.path(),
    )?;
    assert!(p1_dup.contains("placements=1"), "{p1_dup}");

    fs::write(&stop, b"stop")?;
    let st1 = g1.0.take().unwrap().wait()?;
    assert!(st1.success(), "expected clean exit 0, got {st1}");

    let log_file = logs.join("logs").join("server.log");
    let log_text = fs::read_to_string(&log_file)?;
    assert!(!log_text.is_empty(), "server.log must be non-empty");
    assert!(log_text.contains(&addr1), "{log_text}");
    assert!(log_text.contains(&pin1), "{log_text}");
    assert!(log_text.contains("boundary save completed"), "{log_text}");
    let crash_dir = logs.join("crashes");
    if crash_dir.try_exists()? {
        assert_eq!(fs::read_dir(&crash_dir)?.count(), 0);
    }

    // 第二轮重启：同目录同 SPKI 指纹，验证方块持久化与跨重启 OpId 幂等。
    fs::remove_file(&stop)?;
    let (mut g2, addr2, pin2) = spawn_live(&demo, &logs, &stop)?;
    assert_eq!(pin2, demo_pin);
    stock(&demo, &addr2, &pin2)?;

    let s2 = run_ok(
        &[
            "scene",
            &addr2,
            "tcp",
            "p2",
            "--pin",
            &pin2,
            "--table",
            "demo/names",
            "--ticket",
            "demo/ticket",
            "2",
            "0",
            "0",
            "0",
        ],
        work.path(),
    )?;
    assert!(s2.contains("blocks=2"), "{s2}");

    let dup_restart = run_ok(
        &[
            "place",
            &addr2,
            "tcp",
            "p2",
            "--pin",
            &pin2,
            "--ticket",
            "demo/ticket",
            "10",
            "2",
            "3",
            "4",
            "base:stone",
        ],
        work.path(),
    )?;
    assert!(dup_restart.contains("placements=1"), "{dup_restart}");

    let p2 = run_ok(
        &[
            "place",
            &addr2,
            "quic",
            "p2",
            "--pin",
            &pin2,
            "--ticket",
            "demo/ticket",
            "11",
            "1",
            "3",
            "4",
            "base:stone",
        ],
        work.path(),
    )?;
    assert!(p2.contains("placements=2"), "{p2}");

    fs::write(&stop, b"stop")?;
    let st2 = g2.0.take().unwrap().wait()?;
    assert!(st2.success(), "expected clean exit 0 on restart, got {st2}");
    Ok(())
}

#[cfg(unix)]
#[test]
fn live_sigterm_exits_cleanly_and_saves_boundary() -> Result<()> {
    let work = tempfile::tempdir()?;
    let demo = work.path().join("demo");
    let logs = work.path().join("logs");
    let stop = work.path().join("unused.stop");
    init_demo(&demo)?;
    let (mut g, _, _) = spawn_live(&demo, &logs, &stop)?;
    let pid = g.0.as_ref().unwrap().id().to_string();
    let kill = Command::new("kill").args(["-TERM", &pid]).status()?;
    ensure!(kill.success(), "failed to send SIGTERM");
    let status = g.0.take().unwrap().wait()?;
    assert!(
        status.success(),
        "expected clean exit 0 on SIGTERM: {status}"
    );
    let log_text = fs::read_to_string(logs.join("logs").join("server.log"))?;
    assert!(log_text.contains("reason=sigterm"), "{log_text}");
    assert!(log_text.contains("boundary save completed"), "{log_text}");
    Ok(())
}
