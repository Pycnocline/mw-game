//! 真实转储自检：测试进程转储自己，并检查文件是合法的 minidump。
//! 不用默认测试框架，因为 Linux 的辅助副本会重新执行本程序，必须先进入 `main`。

use mw_crashdump::{run_helper_if_requested, write_dump, DumpConfig};

fn main() {
    run_helper_if_requested();
    if !cfg!(any(
        target_os = "linux",
        target_os = "windows",
        target_os = "macos"
    )) {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mw-crashdump-self-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = DumpConfig::new(&dir);
    cfg.enabled = true;
    let path = write_dump(&cfg, 99)
        .expect("转储应当成功")
        .expect("已开启应返回路径");
    let bytes = std::fs::read(&path).expect("读转储");
    assert!(bytes.len() > 1024, "转储过小：{}", bytes.len());
    assert_eq!(&bytes[..4], b"MDMP", "文件头不是 minidump");
    assert_eq!(path.file_name().unwrap(), "crash-99.dmp");
    let _ = std::fs::remove_dir_all(&dir);
    println!("dump_self ok ({} bytes)", bytes.len());
}
