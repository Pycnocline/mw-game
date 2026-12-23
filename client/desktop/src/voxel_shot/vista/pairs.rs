//! 只把原装验收景观交给离线工具。机位与风的时刻沿用普通截图。

use super::{camera, Cube, Renderer, Tier, Vista, VistaView};
use mw_graphics::voxel::{layers, pack::ShaderPack};
use std::env;
use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// 先检查截图分派，避免其他入口接管命令后只生成普通截图。
pub(in crate::voxel_shot) fn check_dispatch(
    get: impl Fn(&'static str) -> Option<OsString>,
) -> Result<(), String> {
    if get("MW_VISTA_PAIRS").is_none_or(|s| s.is_empty()) {
        return Ok(());
    }
    if get("MW_VISTA").is_none_or(|s| s.is_empty()) {
        return Err("验收导出请用 MW_VISTA 指定景观存档".into());
    }
    for key in ["MW_RIGS", "MW_VEHICLES", "MW_RING", "MW_FORGE", "MW_CAMPUS"] {
        if get(key).is_some() {
            return Err(format!("验收导出不能同时设置 {key}"));
        }
    }
    Ok(())
}

/// 只有验收导出拒绝占位贴图和光影回退。普通截图由原入口处理。
pub(super) fn enable(
    gpu: &mut Renderer,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
    tier: Tier,
) -> Result<Vec<String>, String> {
    let (tiles, problems) = crate::voxel_pack::tiles(blocks, named);
    if !problems.is_empty() {
        return Err(problems.join("\n"));
    }
    let pack = ShaderPack::builtin_for(tier);
    let used = gpu.enable_voxels(&tiles, &pack)?;
    if used != pack.origin {
        return Err(format!("验收光影发生回退，实际为{used}"));
    }
    let (_, device) = gpu.voxels().ok_or("未启用体素渲染")?;
    let limit =
        (device.limits().max_texture_array_layers as usize).min(layers::PAGE) * layers::PAGES;
    if tiles.layers.len() > limit && layers::dedupe(&tiles, limit).dropped > 0 {
        return Err("设备贴图层数不足，无法完整渲染验收景观".into());
    }
    Ok(vec![format!("着色器：{used}")])
}

/// 通过检查的验收序列。
pub(super) struct Export {
    vista: Vista,
    out: PathBuf,
    frames: u32,
}

/// 在打开世界之前检查预设，避免把空目录当成新世界生成，或把换名的其他存档当成验收景观。
pub(super) fn request(
    world: &Path,
    at: &VistaView,
    fly: bool,
    tier: Tier,
    frames: u32,
) -> Result<Option<Export>, String> {
    let Some(out) = env::var_os("MW_VISTA_PAIRS").filter(|p| !p.is_empty()) else {
        return Ok(None);
    };
    if fly || tier != Tier::High || env::var("MW_GLOW").as_deref() != Ok("1") || frames < 2 {
        return Err("验收导出要求 MW_VISTA、--high、MW_GLOW=1 和 MW_STEPS 至少为 2".into());
    }
    for key in [
        "MW_TURN",
        "MW_TILT",
        "MW_LIFT",
        "MW_TIME",
        "MW_HOURS",
        "MW_WEATHER",
        "MW_TRACE",
        "MW_MIRROR",
        "MW_CARTS",
        "MW_COVER",
        "MW_BLUR",
        "MW_PACK",
        "MW_UPSCALE",
        "MW_FRAMEGEN",
        "MW_FILM",
        "MW_CLOUDS",
    ] {
        if env::var_os(key).is_some() {
            return Err(format!("验收导出请取消 {key}，使用固定的景观设置"));
        }
    }
    if crate::storage::block_pack().layer().is_some() {
        return Err("验收导出需要使用经典材质包".into());
    }
    let meta = mw_save::read_world_meta(world).map_err(|e| e.to_string())?;
    let vista =
        identify(world, at, &meta).ok_or("景观存档的预设、种子、目录名和机位必须与验收景观一致")?;
    Ok(Some(Export {
        vista,
        out: out.into(),
        frames,
    }))
}

fn identify(world: &Path, at: &VistaView, meta: &mw_save::WorldMeta) -> Option<Vista> {
    let vista = Vista::from_preset(meta.records.get("generator.preset")?)?;
    let slug = world.file_name()?.to_str()?;
    (meta.seed == 1 && slug == vista.slug() && *at == vista.view()).then_some(vista)
}

impl Export {
    /// 只输出验收集，不叠加界面，也不再经过普通截图流程。
    pub(super) fn run(
        self,
        gpu: &mut Renderer,
        cubes: &[Cube],
        display: [u32; 2],
    ) -> Result<(), String> {
        let at = self.vista.view();
        mw_lab_reconstruction::export_vista(
            gpu,
            self.vista.slug(),
            &self.out,
            display,
            self.frames,
            |index, walking| camera(&at, cubes, moment(self.frames - 1 - index, walking)),
        )
    }
}

/// 走动的末帧在静止热身 64 帧之前，静止的末帧固定在第 0 秒。
fn moment(remaining: u32, walking: bool) -> (f32, f32) {
    let left = remaining as f32;
    if walking {
        (left, left + 65.)
    } else {
        (0., left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn export_requires_one_vista_without_competing_snapshot_modes() {
        let check = |keys: &[&str]| check_dispatch(|key| keys.contains(&key).then(|| "dir".into()));
        assert!(check(&["MW_RIGS"]).is_ok());
        assert!(check(&["MW_VISTA_PAIRS"]).is_err());
        assert!(check(&["MW_VISTA_PAIRS", "MW_VISTA"]).is_ok());
        for key in ["MW_RIGS", "MW_VEHICLES", "MW_RING", "MW_FORGE", "MW_CAMPUS"] {
            assert!(check(&["MW_VISTA_PAIRS", "MW_VISTA", key]).is_err());
        }
    }

    #[test]
    fn only_the_matching_showcase_save_and_view_are_accepted() {
        let mut meta = mw_save::WorldMeta {
            seed: 1,
            ..Default::default()
        };
        for vista in Vista::ALL {
            let dir = Path::new(vista.slug());
            let mut at = vista.view();
            meta.records
                .insert("generator.preset".into(), vista.preset());
            assert_eq!(identify(dir, &at, &meta), Some(vista));
            assert_eq!(identify(Path::new("campus"), &at, &meta), None);
            at.hours += 1.;
            assert_eq!(identify(dir, &at, &meta), None);
        }
        let v = Vista::LampRoom;
        let dir = Path::new(v.slug());
        meta.records
            .insert("generator.preset".into(), Vista::MoonCove.preset());
        assert_eq!(identify(dir, &v.view(), &meta), None);
        meta.records.insert("generator.preset".into(), v.preset());
        meta.seed = 2;
        assert_eq!(identify(dir, &v.view(), &meta), None);
    }

    #[test]
    fn both_sequences_end_at_the_snapshot_camera_with_distinct_wind_times() {
        assert_eq!(moment(0, true), (0., 65.));
        assert_eq!(moment(0, false), (0., 0.));
        assert_eq!(moment(23, true), (23., 88.));
        assert_eq!(moment(23, false), (0., 23.));
    }
}
