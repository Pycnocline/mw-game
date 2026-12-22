//! 原生 Metal 后端入口：解析 `--backend` / `MW_BACKEND`，并在 macOS 上提供离屏冒烟、截图与交互预览。

#[cfg(target_os = "macos")]
mod preview;
#[cfg(target_os = "macos")]
mod scene;

use std::env;
use std::ffi::OsString;
#[cfg(target_os = "macos")]
use std::path::Path;

/// 桌面客户端可选的图形后端；默认始终为 `Wgpu`，重启即可回退。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RenderBackend {
    Wgpu,
    Metal,
}

/// 结合命令行参数与环境变量 `MW_BACKEND` 解析目标渲染后端。
pub(crate) fn resolve_backend(args: &[OsString]) -> Result<RenderBackend, String> {
    let env_val = env::var("MW_BACKEND").ok();
    parse_backend(args, env_val.as_deref())
}

/// 纯函数解析：`--backend=metal` / `--backend metal` 优先于 `MW_BACKEND`。
pub(crate) fn parse_backend(
    args: &[OsString],
    env_val: Option<&str>,
) -> Result<RenderBackend, String> {
    let mut cli_choice: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        let Some(arg) = args[i].to_str() else {
            i += 1;
            continue;
        };
        if let Some(val) = arg.strip_prefix("--backend=") {
            cli_choice = Some(val.to_string());
        } else if arg == "--backend" {
            let next = args
                .get(i + 1)
                .and_then(|v| v.to_str())
                .ok_or_else(|| "--backend 需要参数：wgpu 或 metal".to_string())?;
            cli_choice = Some(next.to_string());
            i += 1;
        }
        i += 1;
    }
    if let Some(raw) = cli_choice {
        return parse_backend_name(&raw);
    }
    if let Some(raw) = env_val.map(str::trim).filter(|s| !s.is_empty()) {
        return parse_backend_name(raw);
    }
    Ok(RenderBackend::Wgpu)
}

fn parse_backend_name(raw: &str) -> Result<RenderBackend, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "wgpu" => Ok(RenderBackend::Wgpu),
        "metal" => Ok(RenderBackend::Metal),
        other => Err(format!("未知渲染后端 `{other}`，仅支持 wgpu 或 metal")),
    }
}

/// 在 `--backend=metal` / `MW_BACKEND=metal` 时分派离屏冒烟、截图或交互窗口。
pub(crate) fn dispatch(args: &[OsString], is_smoke: bool, time: f32) -> Result<(), String> {
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (args, is_smoke, time);
        Err("原生 Metal 后端仅支持 macOS；请使用默认的 wgpu 后端".into())
    }
    #[cfg(target_os = "macos")]
    {
        use mw_telemetry::Level;
        if is_smoke {
            let res = smoke();
            match &res {
                Ok(()) => crate::diag::log(Level::Info, "mw_desktop", "metal smoke ok"),
                Err(e) => crate::diag::log(
                    Level::Error,
                    "mw_desktop",
                    &format!("metal smoke failed: {e}"),
                ),
            }
            return res;
        }
        if let Some(i) = args.iter().position(|v| v == "--snapshot") {
            let path = args
                .get(i + 1)
                .ok_or_else(|| mw_ui::i18n::tr("desk.main.snapshot_path_missing"))?;
            return snapshot(Path::new(path), time);
        }
        preview::run_window(time)
    }
}

#[cfg(target_os = "macos")]
fn preferred_upscale(report: &mw_metal::MetalReport) -> mw_metal::UpscaleMode {
    if report.metalfx_temporal {
        mw_metal::UpscaleMode::MetalFxTemporal
    } else if report.metalfx_spatial {
        mw_metal::UpscaleMode::MetalFxSpatial
    } else {
        mw_metal::UpscaleMode::Off
    }
}

#[cfg(target_os = "macos")]
fn print_report(r: &mw_metal::MetalReport) {
    println!(
        "Metal 设备: {} | 家族: {} ({}) | 统一内存: {} | MetalFX(时域={} 空间={} 插帧={})",
        r.device_name,
        r.metal_family,
        r.apple_gpu_family,
        r.has_unified_memory,
        r.metalfx_temporal,
        r.metalfx_spatial,
        r.metalfx_frame_interpolation,
    );
}

#[cfg(target_os = "macos")]
fn smoke() -> Result<(), String> {
    let size = [640, 360];
    let mut renderer = mw_metal::Renderer::offscreen(size)?;
    let report = renderer.report().clone();
    print_report(&report);
    let mode = preferred_upscale(&report);
    renderer.set_upscale(0.67, mode);
    scene::upload_demo_voxels(&mut renderer);
    let cubes = scene::demo_cubes();
    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    let mut last = mw_metal::FrameStats::default();
    for step in 0..2 {
        let eye = glam::Vec3::new(0.15 * step as f32, 3.2, 10.5);
        let forward = (glam::Vec3::new(0.0, 1.0, 0.0) - eye).normalize();
        let frame = scene::demo_frame(eye, forward, step as f32 * 0.016, &cubes);
        let out = scene::status_hud(&ctx, size, &report, last, mode, 0.67);
        last = renderer.draw(&frame, &ctx, out, None)?;
    }
    renderer.wait_idle();
    println!(
        "Metal 冒烟通过: render={}x{} -> output={}x{} | mode={:?} | upscaled={} | cubes={} chunks={}",
        last.render_size[0],
        last.render_size[1],
        last.output_size[0],
        last.output_size[1],
        last.upscale_mode,
        last.upscaled,
        last.cubes_drawn,
        last.chunks_drawn,
    );
    Ok(())
}

#[cfg(target_os = "macos")]
fn snapshot(path: &Path, time: f32) -> Result<(), String> {
    let size = [1280, 720];
    let mut renderer = mw_metal::Renderer::offscreen(size)?;
    renderer.set_time_of_day(time);
    let report = renderer.report().clone();
    let mode = preferred_upscale(&report);
    renderer.set_upscale(0.67, mode);
    scene::upload_demo_voxels(&mut renderer);
    let cubes = scene::demo_cubes();
    let ctx = egui::Context::default();
    crate::storage::fonts(&ctx);
    let mut last = mw_metal::FrameStats::default();
    for step in 0..4 {
        let angle = (step as f32) * 0.03;
        let eye = glam::Vec3::new(angle.sin() * 11.0, 4.2, angle.cos() * 11.0);
        let forward = (glam::Vec3::new(0.0, 1.2, 0.0) - eye).normalize();
        let frame = scene::demo_frame(eye, forward, step as f32 * 0.016, &cubes);
        let out = scene::status_hud(&ctx, size, &report, last, mode, 0.67);
        let target = (step == 3).then_some(path);
        last = renderer.draw(&frame, &ctx, out, target)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn os(items: &[&str]) -> Vec<OsString> {
        items.iter().map(OsString::from).collect()
    }

    #[test]
    fn backend_defaults_to_wgpu() {
        assert_eq!(parse_backend(&[], None), Ok(RenderBackend::Wgpu));
        assert_eq!(parse_backend(&[], Some("")), Ok(RenderBackend::Wgpu));
        assert_eq!(
            parse_backend(&os(&["--smoke"]), None),
            Ok(RenderBackend::Wgpu)
        );
    }

    #[test]
    fn backend_parses_cli_and_env() {
        assert_eq!(
            parse_backend(&os(&["--backend=metal"]), None),
            Ok(RenderBackend::Metal)
        );
        assert_eq!(
            parse_backend(&os(&["--backend", "wgpu"]), Some("metal")),
            Ok(RenderBackend::Wgpu)
        );
        assert_eq!(
            parse_backend(&os(&["--backend", "METAL"]), None),
            Ok(RenderBackend::Metal)
        );
        assert_eq!(parse_backend(&[], Some("metal")), Ok(RenderBackend::Metal));
    }

    #[test]
    fn backend_rejects_invalid_or_missing_values() {
        assert!(parse_backend(&os(&["--backend=vulkan"]), None).is_err());
        assert!(parse_backend(&os(&["--backend"]), None).is_err());
        assert!(parse_backend(&[], Some("unknown")).is_err());
    }
}
