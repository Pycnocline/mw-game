//! 只用项目画面制作时域重建的训练、验证和验收数据。
#![warn(missing_docs)]

mod export;
mod reference;
pub mod scenes;

use export::Clip;
use mw_graphics::{voxel::pack::ShaderPack, Renderer};
use mw_scene::scene::Frame;
use scenes::{Route, Scene, Sequence, Split};
use std::path::Path;

/// 同一批样本的输出画幅、每段帧数和每边参考采样数。
#[derive(Debug, Clone, Copy)]
pub struct Settings {
    /// 输出尺寸。输入每边为其一半。
    pub display: [u32; 2],
    /// 一段连续的帧数。
    pub frames: u32,
    /// 每边 2 或 4 个采样点。
    pub grid: u32,
}

impl Settings {
    fn validate(self) -> Result<(), String> {
        if !(2..=10000).contains(&self.frames) || !matches!(self.grid, 2 | 4) {
            return Err("帧数须为 2 到 10000，参考网格边长须为 2 或 4".into());
        }
        if self
            .display
            .iter()
            .any(|&v| v < 256 || v % 2 != 0 || v > 8192 / self.grid)
        {
            return Err("输出宽高须为至少 256 的偶数，参考画面每边不得超过 8192".into());
        }
        Ok(())
    }
}

/// 独立小场景。场景只能从训练和验证的枚举中选，不能传入验收存档。
pub fn export_scene(
    out: &Path,
    settings: Settings,
    split: Split,
    scene: Scene,
    seed: u64,
) -> Result<(), String> {
    export_route(out, settings, split, scene, seed, Route::Original)
}

/// 按给定机位导出小场景，额外路径只供离线实验。
pub fn export_route(
    out: &Path,
    settings: Settings,
    split: Split,
    scene: Scene,
    seed: u64,
    route: Route,
) -> Result<(), String> {
    settings.validate()?;
    // 横移按直线前进，限制路径长度，避免穿过室内场景的墙面。
    if route == Route::Stress && settings.frames > 64 {
        return Err("横移采集最多支持 64 帧".into());
    }
    if seed >= 1 << 61 {
        return Err("基础种子须小于 2 的 61 次方".into());
    }
    let sequence = Sequence::for_route(split, scene, seed, route);
    let clip = Clip {
        split: split.name(),
        scene: scene.name(),
        path: sequence.path(),
        seed: sequence.seed(),
        settings,
    };
    let mut gpu = Renderer::offscreen(settings.display, false)?;
    gpu.set_glow(true)?;
    gpu.set_multisample(false)?;
    gpu.enable_voxels(&scenes::tiles()?, &ShaderPack::builtin_high())?;
    sequence.upload(&mut gpu)?;
    clip.write(
        out,
        &mut gpu,
        |i| sequence.frame(i),
        |gpu, i| sequence.animate(gpu, i),
    )
}

/// 仅供验收景观入口使用。两条路径分别从空历史开始，固定写入验收集。
/// 调用方负责核对景观存档，以相同的场景和机位函数提供静止和行走画面。
pub fn export_vista<'a>(
    gpu: &mut Renderer,
    slug: &str,
    out: &Path,
    display: [u32; 2],
    frames: u32,
    camera: impl Fn(u32, bool) -> Frame<'a>,
) -> Result<(), String> {
    let settings = Settings {
        display,
        frames,
        grid: 2,
    };
    settings.validate()?;
    if slug.is_empty() || !slug.bytes().all(|b| b.is_ascii_lowercase() || b == b'-') {
        return Err("景观标识无效".into());
    }
    for (path, walking) in [("walk", true), ("still", false)] {
        let clip = Clip {
            split: "vista",
            scene: slug,
            path,
            seed: 1,
            settings,
        };
        clip.write(out, gpu, |i| camera(i, walking), |_, _| Ok(()))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reject_ambiguous_or_unsupported_pairs_before_opening_device() {
        let valid = Settings {
            display: [512, 288],
            frames: 2,
            grid: 2,
        };
        assert!(valid.validate().is_ok());
        for invalid in [
            Settings { frames: 1, ..valid },
            Settings { grid: 1, ..valid },
            Settings {
                display: [512, 254],
                ..valid
            },
            Settings {
                display: [511, 288],
                ..valid
            },
            Settings {
                display: [u32::MAX, 288],
                ..valid
            },
        ] {
            assert!(invalid.validate().is_err());
        }
        let long = Settings {
            frames: 65,
            ..valid
        };
        assert!(export_route(
            Path::new("."),
            long,
            Split::Train,
            Scene::Turn,
            2,
            Route::Stress
        )
        .is_err());
        assert!(export_scene(Path::new("."), valid, Split::Train, Scene::Turn, 1 << 61).is_err());
    }
}
