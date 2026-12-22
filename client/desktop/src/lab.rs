//! 实验版接线（`lab` 编译开关）：单独的存档根、命令行开关和运行正常的确认。
//!
//! `--lab-list` 列出实验，`--lab 编号` 打开，`--lab-no 编号` 关闭，`--lab-off` 本次全关，
//! `--lab-import 世界目录` 把一个现有世界复制进实验版。这些开关和性能测试在游戏里的实验页也能点。

pub mod bench;
mod frame_feed;
mod horizon_feed;
mod radiance_feed;

pub use frame_feed::line as frame_line;
pub use horizon_feed::{fog, wait as wait_far};
pub use radiance_feed::busy;

use mw_graphics::Renderer;
use mw_lab::{Session, EXPERIMENTS};
use mw_lab_occlusion::Occlusion;
use mw_play::{FrameOutput, VoxelGame};
use mw_ui::{menu::LabRow, Ui};
use std::ffi::OsString;
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// 连续运行这么久算正常，撤掉布防标记。
const HEALTHY_AFTER: Duration = Duration::from_secs(60);

static STATE: OnceLock<Mutex<State>> = OnceLock::new();

struct State {
    session: Session,
    started: Instant,
    confirmed: bool,
    /// 实验项交给界面了没有。
    listed: bool,
}

fn value<'a>(args: &'a [OsString], key: &str) -> Result<Option<&'a OsString>, String> {
    match args.iter().position(|v| v == key) {
        None => Ok(None),
        Some(i) => args
            .get(i + 1)
            .map(Some)
            .ok_or_else(|| format!("{key} 后面缺参数")),
    }
}

/// 处理实验版参数。返回 `true` 表示只是管理命令，做完就退出。
pub fn start(args: &[OsString]) -> Result<bool, String> {
    let dir = crate::storage::directory()?;
    let off = args.iter().any(|v| v == "--lab-off");
    let io = |e: std::io::Error| format!("实验开关读写失败：{e}");
    let mut session = Session::start(&dir, EXPERIMENTS, off).map_err(io)?;
    if session.tripped() {
        eprintln!("上次带实验的运行没有正常结束，实验功能已全部关闭。");
    }
    for (key, on) in [("--lab", true), ("--lab-no", false)] {
        if let Some(id) = value(args, key)? {
            let id = id.to_string_lossy();
            if !session.set(&id, on).map_err(io)? {
                return Err(format!("没有这个实验：{id}"));
            }
        }
    }
    let mut manage = false;
    if args.iter().any(|v| v == "--lab-list") {
        manage = true;
        if session.known().is_empty() {
            println!("目前没有登记的实验。");
        }
        for e in session.known() {
            let mark = if session.chosen(e.id) { "开" } else { "关" };
            println!("[{mark}] {}  {}：{}", e.id, e.title, e.summary);
        }
    }
    if let Some(from) = value(args, "--lab-import")? {
        manage = true;
        import(Path::new(from), &dir)?;
    }
    if manage {
        session.healthy().map_err(io)?;
    }
    let state = State {
        session,
        started: Instant::now(),
        confirmed: manage,
        listed: false,
    };
    STATE
        .set(Mutex::new(state))
        .map_err(|_| "实验状态只能初始化一次".to_string())?;
    Ok(manage)
}

/// 复制一个世界到实验版的存档根，原世界不动。
fn import(from: &Path, root: &Path) -> Result<(), String> {
    if !from.join("world.txt").is_file() {
        return Err(format!("这不是世界目录：{}", from.display()));
    }
    let name = from
        .canonicalize()
        .ok()
        .and_then(|p| p.file_name().map(OsString::from))
        .ok_or("取不到世界目录名")?;
    let to = root.join("worlds").join(name);
    if to.exists() {
        return Err(format!("实验版里已有同名世界：{}", to.display()));
    }
    mw_play::bench::cache::copy_dir_recursive(from, &to)?;
    println!("已复制到 {}", to.display());
    Ok(())
}

fn confirm(state: &mut State) {
    if !state.confirmed {
        state.confirmed = true;
        if let Err(e) = state.session.healthy() {
            eprintln!("实验开关读写失败：{e}");
        }
    }
}

/// 按当前开关装上或撤掉渲染实验。装不上就记下原因，照默认方式画。
pub fn apply(gpu: &mut Renderer, game: &VoxelGame) {
    let Some(Ok(mut s)) = STATE.get().map(Mutex::lock) else {
        return;
    };
    let id = mw_lab_occlusion::ID;
    if !s.session.active(id) {
        gpu.remove_chunk_culler();
    } else if let Err(why) = gpu.set_chunk_culler(|device| Box::new(Occlusion::new(device))) {
        eprintln!("遮挡剔除用不了：{why}");
        s.session.fail(id, why);
    }
    let id = mw_lab_radiance::ID;
    if let Err(why) = radiance_feed::apply(s.session.active(id), gpu, game) {
        eprintln!("间接光用不了：{why}");
        s.session.fail(id, why);
    }
    let id = mw_lab_horizon::ID;
    if let Err(why) = horizon_feed::apply(s.session.active(id), gpu, game) {
        eprintln!("超远视距用不了：{why}");
        s.session.fail(id, why);
    }
    let id = mw_lab_framegen::ID;
    if let Err(why) = frame_feed::apply(s.session.active(id), gpu) {
        eprintln!("插帧用不了：{why}");
        s.session.fail(id, why);
    }
    drop(s);
    crate::voxel_view::fit_fog(gpu, game.view_distance());
}

/// 每帧在网格上传之前调用，给各实验送数据。
pub fn chunks(out: &FrameOutput, game: &VoxelGame) {
    radiance_feed::chunks(out, game);
    horizon_feed::frame(game);
}

/// 实验页要显示的各项。
pub fn rows() -> Vec<LabRow> {
    let Some(Ok(s)) = STATE.get().map(Mutex::lock) else {
        return Vec::new();
    };
    s.session
        .known()
        .iter()
        .map(|e| LabRow {
            title: e.title.into(),
            summary: e.summary.into(),
            on: s.session.chosen(e.id),
            problem: s.session.failure(e.id).map(str::to_string),
        })
        .collect()
}

/// 实验页点了第 `row` 项：存盘并当场生效。
pub fn toggle(row: usize, on: bool, gpu: &mut Renderer, game: &VoxelGame) {
    if let Some(Ok(mut s)) = STATE.get().map(Mutex::lock) {
        let Some(e) = s.session.known().get(row) else {
            return;
        };
        if let Err(why) = s.session.set(e.id, on) {
            eprintln!("实验开关读写失败：{why}");
        }
        // 重新打开后要再跑够一段时间才算正常。
        s.started = Instant::now();
        s.confirmed = false;
    }
    apply(gpu, game);
}

/// 每画一帧调用一次。
pub fn frame(ui: &mut Ui, gpu: &Renderer) {
    if let Some(Ok(mut s)) = STATE.get().map(Mutex::lock) {
        if let Some(why) = gpu.frame_generation_problem() {
            let id = mw_lab_framegen::ID;
            if s.session.failure(id).is_none() {
                eprintln!("插帧中途停了：{why}");
                s.session.fail(id, why);
                s.listed = false;
            }
        }
        if !s.listed {
            s.listed = true;
            drop(s);
            ui.set_lab(rows());
            return;
        }
        if s.started.elapsed() >= HEALTHY_AFTER {
            confirm(&mut s);
        }
    }
}

/// 程序正常退出时调用。
pub fn exit() {
    if let Some(Ok(mut s)) = STATE.get().map(Mutex::lock) {
        confirm(&mut s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn importing_copies_and_never_overwrites() {
        let base = std::env::temp_dir().join(format!("mw-lab-import-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let world = base.join("w1");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(world.join("world.txt"), "seed 1\n").unwrap();
        let root = base.join("lab");
        import(&world, &root).unwrap();
        assert!(root.join("worlds/w1/world.txt").is_file());
        assert!(world.join("world.txt").is_file());
        assert!(import(&world, &root).is_err());
        assert!(import(&base, &root).is_err());
        let _ = std::fs::remove_dir_all(&base);
    }
}
