#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
//! 桌面程序。内容都在库里，见 `lib.rs`。

fn main() -> std::process::ExitCode {
    mw_desktop::main()
}
