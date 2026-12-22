//! 安卓入口：把安装包里的资源解到应用自己的目录，再启动客户端。
//!
//! 只做平台准备工作，游戏本身在 `mw-desktop` 库里。打包脚本是 `tools/android/build.sh`。
//! 在别的平台上这个包只剩解包代码和它的测试。
#![warn(missing_docs)]

mod unpack;

#[cfg(target_os = "android")]
mod bars;
#[cfg(target_os = "android")]
mod entry;

pub use unpack::unpack;
