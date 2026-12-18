#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
mod app;
mod gameui;
mod hold;
mod hud;
mod runtime;
mod session;
mod storage;
mod survival;
mod tag_palette;
mod voxel_app;
mod voxel_pack;
mod voxel_shot;
mod voxel_ui;
mod voxel_view;

use hud::Panel;
use mw_graphics::Renderer;
use mw_scene::world::World;
use session::Session;
use std::{env, path::Path};

/// 版本号与构建标记（滚动测试版由 `MW_BUILD` 注入），显示在窗口标题。
fn build_tag() -> String {
    format!(
        "{} {}",
        env!("CARGO_PKG_VERSION"),
        option_env!("MW_BUILD").unwrap_or("dev")
    )
}

fn smoke() -> Result<(), String> {
    let mut w = World::new(true);
    w.toggle_power()?;
    w.advance(90_000);
    let mut restored = World::restore(&w.save())?;
    if restored.view() != w.view() || w.view()["delivered"] != 3000 {
        return Err("存档恢复失败".into());
    }
    restored.toggle_power()?;
    restored.advance(840_000);
    if restored.view()["stock"] != 10000 {
        return Err("交付失败".into());
    }
    restored.command("collect", 0)?;
    if restored.view()["stock"] != 0 {
        return Err("提货失败".into());
    }
    Ok(())
}

fn snapshot(serial: bool, compat: bool, panel: Panel, path: &Path) -> Result<(), String> {
    let mut game = Session::new(serial);
    game.panel = panel;
    let ctx = egui::Context::default();
    storage::fonts(&ctx);
    let mut gpu = Renderer::offscreen([1600, 1000], compat)?;
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(
            egui::Pos2::ZERO,
            egui::vec2(1600., 1000.),
        )),
        ..Default::default()
    };
    game.render(&mut gpu, &ctx, input, Some(path))?;
    Ok(())
}

fn snapshot_ui(serial: bool, compat: bool, path: &Path) -> Result<(), String> {
    let mut game = Session::new(serial);
    let mut ui = gameui::GameUi::new(Default::default())?;
    ui.demo();
    game.overlay = Some(Box::new(move |ctx| {
        ui.run(ctx);
    }));
    let ctx = egui::Context::default();
    storage::fonts(&ctx);
    let mut gpu = Renderer::offscreen([1600, 1000], compat)?;
    let size = egui::vec2(1600., 1000.);
    let input = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
        ..Default::default()
    };
    game.render(&mut gpu, &ctx, input, Some(path))?;
    Ok(())
}

fn run() -> Result<(), String> {
    let args: Vec<_> = env::args_os().skip(1).collect();
    let has = |key: &str| args.iter().any(|v| v == key);
    if has("--smoke") {
        return smoke();
    }
    if let Some(i) = args.iter().position(|v| v == "--voxel-snapshot") {
        let path = args.get(i + 1).ok_or("请指定截图路径")?;
        return voxel_shot::run(Path::new(path), has("--compat"), has("--high"), 0.45);
    }
    if has("--voxel") {
        return voxel_app::run(has("--compat"), has("--high"));
    }
    let serial = has("--serial");
    let compat = has("--compat");
    if let Some(i) = args.iter().position(|v| v == "--snapshot-ui") {
        let path = args.get(i + 1).ok_or("请指定截图路径")?;
        return snapshot_ui(serial, compat, Path::new(path));
    }
    for (arg, panel) in [
        ("--snapshot", Panel::Play),
        ("--snapshot-orders", Panel::Orders),
    ] {
        if let Some(i) = args.iter().position(|v| v == arg) {
            return snapshot(
                serial,
                compat,
                panel,
                Path::new(args.get(i + 1).ok_or("请指定截图路径")?),
            );
        }
    }
    app::run(serial, compat)
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            std::process::ExitCode::FAILURE
        }
    }
}

#[test]
fn outage_and_collection() {
    smoke().unwrap();
}
