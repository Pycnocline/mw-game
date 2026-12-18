//! Shader packs: a directory holding `voxel.wgsl` (baseline tier) and
//! optionally `voxel_high.wgsl` (shadows, volumetric light, reflections).
//! Anything missing or failing validation falls back to the built-in baseline.
use std::path::Path;

pub const BUILTIN: &str = include_str!("voxel.wgsl");
/// Entry points every pack must provide.
pub const ENTRY_POINTS: [&str; 5] = ["vs", "opaque", "translucent", "sky_vs", "sky_fs"];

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

    /// Reads the best tier available in `dir` that does not exceed `want`.
    pub fn load(dir: Option<&Path>, want: Tier) -> Self {
        let Some(dir) = dir else {
            return Self::builtin();
        };
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let candidates = [
            (want == Tier::High).then_some(("voxel_high.wgsl", Tier::High)),
            Some(("voxel.wgsl", Tier::Baseline)),
        ];
        for (name, tier) in candidates.into_iter().flatten() {
            if let Some(source) = read(name).filter(|s| has_entry_points(s)) {
                return Self {
                    source,
                    tier,
                    origin: format!("{}/{name}", dir.display()),
                };
            }
        }
        Self::builtin()
    }
}

pub fn has_entry_points(source: &str) -> bool {
    ENTRY_POINTS
        .iter()
        .all(|e| source.contains(&format!("fn {e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_declares_every_entry_point() {
        assert!(has_entry_points(BUILTIN));
        assert!(!has_entry_points("fn vs() {}"));
    }

    #[test]
    fn missing_or_broken_directory_falls_back() {
        let dir = std::env::temp_dir().join(format!("mw-pack-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let p = ShaderPack::load(Some(&dir), Tier::High);
        assert_eq!((p.tier, p.origin.as_str()), (Tier::Baseline, "内置基础档"));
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
        std::fs::write(dir.join("voxel_high.wgsl"), format!("// high\n{BUILTIN}")).unwrap();
        assert_eq!(
            ShaderPack::load(Some(&dir), Tier::Baseline).tier,
            Tier::Baseline
        );
        let hi = ShaderPack::load(Some(&dir), Tier::High);
        assert_eq!(hi.tier, Tier::High);
        assert!(hi.source.starts_with("// high"));
    }
}
