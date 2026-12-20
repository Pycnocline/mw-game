//! 崩溃时的内存转储（minidump），仅用于本地调试。
//!
//! 默认关闭；开启后在崩溃时把进程快照写入本地目录，由玩家或开发者自行取用，
//! 本包不联网、不上传。转储可能含玩家内存中的数据，所以不会自动附加到任何报告里。
//!
//! 公开接口只有三组：[`DumpConfig`]（开关、目录与保留上限）、[`write_dump`]（写一份转储）
//! 和 [`run_helper_if_requested`]（Linux 需要在宿主 `main` 最前面调用一次，其他平台为空操作）。
//! 本包不依赖任何项目模块，由宿主把 [`write_dump`] 接到各自的崩溃钩子上。
//!
//! 平台实现：Windows 与 macOS 直接转储当前进程；Linux 无法在进程内部自行 ptrace，
//! 所以由崩溃进程启动自身的一个辅助副本来转储它。其他平台返回 `Unsupported`。
#![warn(missing_docs)]
#![deny(unsafe_code)]

mod config;
mod dump;
mod rotate;

#[cfg(target_os = "linux")]
mod os_linux;
#[cfg(any(target_os = "windows", target_os = "macos"))]
mod os_local;

pub use config::{dump_file_name, DumpConfig, ENV_ENABLE, ENV_MAX_FILES};
pub use dump::{run_helper_if_requested, write_dump};
pub use rotate::prune;
