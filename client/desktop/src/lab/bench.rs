//! 实验页的“跑性能测试”：关掉游戏，离屏跑两遍（实验全关、按当前开关），汇总后打开结果文件夹。
//!
//! 发行版在 Windows 上没有控制台，所以结果写进文件，不靠打印。

use std::ffi::OsStr;
use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

fn myself() -> Result<Command, String> {
    let exe = std::env::current_exe().map_err(|e| format!("找不到程序自身：{e}"))?;
    Ok(Command::new(exe))
}

/// 游戏里点了按钮：另起一个进程做测试，本进程随后正常退出。
pub fn launch(size: [u32; 2]) -> Result<(), String> {
    // 先记下本次运行正常，免得子进程看到布防标记以为上次崩了。
    super::exit();
    myself()?
        .arg("--lab-bench")
        .arg(format!("{}x{}", size[0].max(1), size[1].max(1)))
        .spawn()
        .map_err(|e| format!("性能测试起不来：{e}"))?;
    Ok(())
}

/// 跑一遍子进程，返回它写出的报告；失败时返回原因和它的报错输出。
fn measure(dir: &Path, size: &OsStr, extra: &[&str]) -> String {
    let result = myself().and_then(|mut c| {
        c.arg("--gpu-bench")
            .arg(dir)
            .args(["--high", "--size"])
            .arg(size)
            .args(extra)
            .output()
            .map_err(|e| format!("起不来：{e}"))
    });
    match result {
        Ok(out) => std::fs::read_to_string(dir.join("gpu-bench.md")).unwrap_or_else(|_| {
            format!(
                "这一遍没有跑完（{}）：\n\n```\n{}\n```\n",
                out.status,
                String::from_utf8_lossy(&out.stderr)
            )
        }),
        Err(e) => format!("这一遍没有跑完：{e}\n"),
    }
}

/// `--lab-bench 宽x高` 的本体。
pub fn run(size: Option<&std::ffi::OsString>) -> Result<(), String> {
    let size = size.ok_or("--lab-bench 后面缺画面尺寸")?;
    let stamp = crate::storage::unix_now();
    let dir = crate::storage::directory()?
        .join("bench")
        .join(stamp.to_string());
    std::fs::create_dir_all(&dir).map_err(|e| format!("建立目录失败：{e}"))?;
    let chosen = myself()?
        .arg("--lab-list")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let mut report = format!("# 实验版性能测试\n\n本次开关：\n\n```\n{chosen}```\n");
    for (name, title, extra) in [
        ("off", "实验全关", &["--lab-off"][..]),
        ("on", "按上面的开关", &[][..]),
    ] {
        let part = measure(&dir.join(name), size, extra);
        let _ = write!(report, "\n## {title}\n\n{part}\n");
    }
    let file = dir.join("result.md");
    std::fs::write(&file, report).map_err(|e| format!("写结果失败：{e}"))?;
    open(&dir);
    Ok(())
}

/// 在系统的文件管理器里打开目录。打不开不算失败，结果已经写好了。
fn open(dir: &Path) {
    let opener = if cfg!(windows) {
        "explorer"
    } else if cfg!(target_os = "macos") {
        "open"
    } else {
        "xdg-open"
    };
    if let Err(e) = Command::new(opener).arg(dir).spawn() {
        eprintln!("打不开结果文件夹：{e}");
    }
}
