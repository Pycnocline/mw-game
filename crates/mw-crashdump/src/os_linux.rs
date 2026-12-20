//! Linux：进程不能 ptrace 自己，所以启动自身的辅助副本来转储崩溃进程。
//!
//! 流程：崩溃进程放开 ptrace 权限，用环境变量把 `pid:tid:路径` 交给辅助副本并等待；
//! 辅助副本在 `main` 最前面识别该变量，转储父进程后退出。`unsafe` 仅限几次无内存访问的系统调用。
#![allow(unsafe_code)]

use minidump_writer::minidump_writer::MinidumpWriterConfig;
use std::fs::File;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::Duration;

/// 传给辅助副本的环境变量，值为 `<pid>:<tid>:<输出路径>`。
const HELPER_ENV: &str = "MW_CRASHDUMP_HELPER";
/// 轮询辅助副本的间隔与次数，合计约 20 秒，超时则放弃转储。
const POLL_INTERVAL: Duration = Duration::from_millis(20);
const POLL_LIMIT: u32 = 1000;

/// 在崩溃进程内部调用：启动辅助副本，转储当前进程与当前线程。
pub(crate) fn dump_self(path: &Path) -> io::Result<()> {
    let pid = std::process::id();
    // SAFETY: gettid 无参数、无副作用，只返回当前线程号。
    let tid = unsafe { libc::gettid() };
    let exe = std::env::current_exe()?;
    allow_ptrace(true);
    let spawned = Command::new(exe)
        .env(HELPER_ENV, format!("{pid}:{tid}:{}", path.display()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn();
    let result = spawned.and_then(|mut child| {
        for _ in 0..POLL_LIMIT {
            if let Some(status) = child.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(io::Error::other("转储辅助进程失败"))
                };
            }
            std::thread::sleep(POLL_INTERVAL);
        }
        let _ = child.kill();
        let _ = child.wait();
        Err(io::Error::new(io::ErrorKind::TimedOut, "转储辅助进程超时"))
    });
    allow_ptrace(false);
    result
}

/// 允许（或收回）任意进程 ptrace 本进程，否则开启 Yama 的系统会拒绝辅助副本。
fn allow_ptrace(allow: bool) {
    let who = if allow { libc::PR_SET_PTRACER_ANY } else { 0 };
    // SAFETY: prctl(PR_SET_PTRACER) 只改本进程的 ptrace 许可，参数均为整数。
    unsafe {
        libc::prctl(libc::PR_SET_PTRACER, who as libc::c_ulong, 0, 0, 0);
    }
}

/// 辅助副本入口：识别环境变量，完成转储后直接退出进程。
pub(crate) fn run_helper_if_requested() {
    let Ok(spec) = std::env::var(HELPER_ENV) else {
        return;
    };
    let result = run_helper(&spec);
    resume_parent();
    std::process::exit(if result.is_ok() { 0 } else { 1 });
}

/// 转储失败时也确保崩溃进程不会停在 SIGSTOP 上，让它继续完成原有的崩溃处理。
fn resume_parent() {
    // SAFETY: 只向父进程发送 SIGCONT，不涉及内存。
    unsafe {
        libc::kill(libc::getppid(), libc::SIGCONT);
    }
}

fn run_helper(spec: &str) -> io::Result<()> {
    let mut parts = spec.splitn(3, ':');
    let bad = || io::Error::new(io::ErrorKind::InvalidInput, "辅助参数格式错误");
    let pid: i32 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
    let tid: i32 = parts.next().and_then(|s| s.parse().ok()).ok_or_else(bad)?;
    let path = parts.next().ok_or_else(bad)?;
    let mut file = File::create(path)?;
    MinidumpWriterConfig::new(pid, tid)
        .write(&mut file)
        .map(|_| ())
        .map_err(|e| io::Error::other(e.to_string()))
}
