//! 体素渲染器用到的全部着色器源码，给校验测试用。加新的着色器时在这里登记。
use super::pack::{ShaderPack, Tier};

pub(crate) fn shader_sources() -> Vec<(String, String)> {
    let mut all = Vec::new();
    for tier in [Tier::Baseline, Tier::Low, Tier::High, Tier::Top] {
        let pack = ShaderPack::builtin_for(tier);
        let varying = if pack.caps().deferred { "Solid" } else { "Out" };
        // 支不支持双源混合的显卡各用一种写法。
        for dual in [true, false] {
            let counted = super::overdraw::source(&pack, varying, dual);
            all.push((format!("{} 计数，双源 {dual}", pack.origin), counted));
            all.push((format!("{}，双源 {dual}", pack.origin), pack.compiled(dual)));
        }
    }
    let frame = include_str!("shaders/frame.wgsl");
    all.extend(
        [
            ("frame", frame),
            ("heavens", super::heavens::SHADER),
            ("rain", super::rain::SOURCE),
            ("energy", super::energy::SOURCE),
            ("plume", super::plume::SOURCE),
            ("particles", super::particles::SOURCE),
            ("soften", include_str!("shaders/top/soften.wgsl")),
            ("crack", super::crack::SOURCE),
            ("waves", include_str!("shaders/top/waves.wgsl")),
            ("mirror_blur", include_str!("shaders/top/mirror_blur.wgsl")),
        ]
        .map(|(name, source)| (name.to_owned(), source.to_owned())),
    );
    all
}
