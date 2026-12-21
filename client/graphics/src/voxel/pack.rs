//! Shader packs: a directory holding `voxel.wgsl` (baseline tier) and
//! optionally `voxel_high.wgsl` (shadows, volumetric light, reflections).
//! Anything missing or failing validation falls back to the built-in baseline.
//!
//! Chunk origins arrive in a read-only storage buffer at `@group(2) @binding(0)`
//! (`array<vec4<f32>>`), indexed by the vertex stage's `instance_index`; every
//! chunk is drawn with its own first instance. 动态模型的原点恒为 0，世界坐标已预烘焙进顶点。
//! `shadow_vs` 不保证每帧执行（阴影图按滞回与脏标志缓存复用），高阶着色器包不应在
//! `shadow_vs` 中依赖随时间逐帧变化的顶点位移。
//! `range.w` 是贴图细节偏移，超分低分辨率绘制时为负，其余时候为 0；包可以不用它。
//! 像素运动信息由渲染器自己的着色器生成，包无需输出。
use std::path::Path;

pub const BUILTIN: &str = include_str!("voxel.wgsl");
pub const BUILTIN_HIGH: &str = include_str!("voxel_high.wgsl");
/// Entry points every pack must provide.
pub const ENTRY_POINTS: [&str; 5] = ["vs", "opaque", "translucent", "sky_vs", "sky_fs"];
/// Extra entry point the high tier must provide for the shadow pass.
pub const HIGH_ENTRY_POINTS: [&str; 1] = ["shadow_vs"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Baseline,
    High,
}

#[derive(Clone, Debug)]
pub struct ShaderPack {
    pub source: String,
    pub tier: Tier,
    /// Where the source came from, for logs.
    pub origin: String,
}

impl ShaderPack {
    pub fn builtin() -> Self {
        Self {
            source: BUILTIN.into(),
            tier: Tier::Baseline,
            origin: "内置基础档".into(),
        }
    }

    pub fn builtin_high() -> Self {
        Self {
            source: BUILTIN_HIGH.into(),
            tier: Tier::High,
            origin: "内置高档".into(),
        }
    }

    /// Built-in pack for a tier.
    pub fn builtin_for(tier: Tier) -> Self {
        match tier {
            Tier::Baseline => Self::builtin(),
            Tier::High => Self::builtin_high(),
        }
    }

    /// Reads the best tier available in `dir` that does not exceed `want`.
    pub fn load(dir: Option<&Path>, want: Tier) -> Self {
        let Some(dir) = dir else {
            return Self::builtin_for(want);
        };
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let candidates = [
            (want == Tier::High).then_some(("voxel_high.wgsl", Tier::High)),
            Some(("voxel.wgsl", Tier::Baseline)),
        ];
        for (name, tier) in candidates.into_iter().flatten() {
            if let Some(source) = read(name).filter(|s| has_entry_points(s, tier)) {
                return Self {
                    source,
                    tier,
                    origin: format!("{}/{name}", dir.display()),
                };
            }
        }
        Self::builtin_for(want)
    }
}

pub fn has_entry_points(source: &str, tier: Tier) -> bool {
    let extra: &[&str] = if tier == Tier::High {
        &HIGH_ENTRY_POINTS
    } else {
        &[]
    };
    ENTRY_POINTS
        .iter()
        .chain(extra)
        .all(|e| source.contains(&format!("fn {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_declares_every_entry_point() {
        assert!(has_entry_points(BUILTIN, Tier::Baseline));
        assert!(has_entry_points(BUILTIN_HIGH, Tier::High));
        assert!(
            !has_entry_points(BUILTIN, Tier::High),
            "no shadow pass entry"
        );
        assert!(!has_entry_points("fn vs() {}", Tier::Baseline));
    }

    #[test]
    fn missing_or_broken_directory_falls_back() {
        let dir = std::env::temp_dir().join(format!("mw-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = ShaderPack::load(Some(&dir), Tier::High);
        assert_eq!((p.tier, p.origin.as_str()), (Tier::High, "内置高档"));
        std::fs::write(dir.join("voxel.wgsl"), "// no entry points").unwrap();
        assert_eq!(
            ShaderPack::load(Some(&dir), Tier::Baseline).origin,
            "内置基础档"
        );
    }

    #[test]
    fn high_tier_is_used_only_when_requested_and_present() {
        let dir = std::env::temp_dir().join(format!("mw-pack-hi-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("voxel.wgsl"), BUILTIN).unwrap();
        std::fs::write(
            dir.join("voxel_high.wgsl"),
            format!("// high\n{BUILTIN_HIGH}"),
        )
        .unwrap();
        assert_eq!(
            ShaderPack::load(Some(&dir), Tier::Baseline).tier,
            Tier::Baseline
        );
        let hi = ShaderPack::load(Some(&dir), Tier::High);
        assert_eq!(hi.tier, Tier::High);
        assert!(hi.source.starts_with("// high"));
    }
}
