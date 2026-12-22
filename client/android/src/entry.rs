//! 系统启动应用时调用的函数。

use std::{env, path::Path};
use winit::{
    event_loop::EventLoop,
    platform::android::{activity::AndroidApp, EventLoopBuilderExtAndroid},
};

/// 安装包里资源归档的名字，打包脚本写入。
const ARCHIVE: &std::ffi::CStr = c"assets.tar";

/// 每次打包都不同，换了安装包才重新解资源。
fn build() -> String {
    format!(
        "{} {}",
        env!("CARGO_PKG_VERSION"),
        option_env!("MW_BUILD").unwrap_or("dev")
    )
}

fn prepare(app: &AndroidApp, root: &Path) -> Result<(), String> {
    let archive = app
        .asset_manager()
        .open(ARCHIVE)
        .ok_or("安装包里没有资源归档")?;
    crate::unpack(archive, &build(), root).map_err(|e| format!("解包资源失败：{e}"))?;
    env::set_current_dir(root).map_err(|e| e.to_string())
}

fn run(app: AndroidApp) -> Result<(), String> {
    let root = app.internal_data_path().ok_or("系统没有给出数据目录")?;
    env::set_var("HOME", &root);
    env::set_var("TMPDIR", &root);
    env::set_var("MW_SAVE_DIR", root.join("save"));
    crate::bars::hide(&app);
    prepare(&app, &root)?;
    let windows = EventLoop::builder()
        .with_android_app(app)
        .build()
        .map_err(|e| e.to_string())?;
    mw_desktop::play(windows)
}

/// 由 `android-activity` 在新线程里调用，标准输出和错误会进系统日志。
#[no_mangle]
fn android_main(app: AndroidApp) {
    let code = match run(app) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("启动失败：{e}");
            1
        }
    };
    // 窗口循环在一个进程里只能建一次。不结束进程的话，再次点开图标就起不来。
    std::process::exit(code);
}
