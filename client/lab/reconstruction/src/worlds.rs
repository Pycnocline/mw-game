//! 由调用方提供真实世界画面的训练序列。固定写入训练集，并带上现有算法的输出，
//! 供“在现有结果上修正”的网络当输入；监督目标仍然只有高采样参考。
use super::{export::Clip, Options, Settings};
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use std::path::Path;

/// 一段训练序列的标识和画幅。
#[derive(Debug, Clone, Copy)]
pub struct WorldClip<'a> {
    /// 场景类别，只用小写字母和连字符。
    pub scene: &'a str,
    /// 机位类别。
    pub path: &'a str,
    /// 生成世界和机位用的种子。
    pub seed: u64,
    /// 画幅、帧数和参考采样。
    pub settings: Settings,
}

/// 从空历史开始录一段。调用方先准备好世界，不得传入验收景观。
pub fn export_world<'a>(
    gpu: &mut Renderer,
    out: &Path,
    clip: WorldClip<'_>,
    camera: impl Fn(u32) -> Frame<'a>,
    animate: impl Fn(&mut Renderer, u32) -> Result<(), String>,
) -> Result<(), String> {
    clip.settings.validate()?;
    let plain = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_lowercase() || b == b'-');
    if !plain(clip.scene) || !plain(clip.path) {
        return Err("场景和机位标识无效".into());
    }
    Clip {
        split: "train",
        scene: clip.scene,
        path: clip.path,
        seed: clip.seed,
        settings: clip.settings,
        options: Options::default(),
        compare: true,
    }
    .write(out, gpu, camera, animate)
}
