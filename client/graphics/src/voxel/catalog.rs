//! 体素渲染器用到的全部着色器源码，给校验测试用。加新的着色器时在这里登记。
use super::pack::{ShaderPack, Tier};

pub(crate) fn shader_sources() -> Vec<(String, String)> {
    let mut all = Vec::new();
    for tier in [Tier::Baseline, Tier::Low, Tier::High, Tier::Top] {
        let pack = ShaderPack::builtin_for(tier);
        let varying = if pack.caps().deferred { "Solid" } else { "Out" };
        let counted = super::overdraw::source(&pack, varying);
        all.push((format!("{} 计数", pack.origin), counted));
        all.push((pack.origin, pack.source));
    }
    let frame = include_str!("shaders/frame.wgsl");
    all.extend(
        [
            ("frame", frame),
            ("heavens", super::heavens::SHADER),
            ("rain", super::rain::SOURCE),
            ("energy", super::energy::SOURCE),
            ("plume", super::plume::SOURCE),
            ("crack", super::crack::SOURCE),
            ("waves", include_str!("shaders/top/waves.wgsl")),
            ("mirror_blur", include_str!("shaders/top/mirror_blur.wgsl")),
        ]
        .map(|(name, source)| (name.to_owned(), source.to_owned())),
    );
    all
}
