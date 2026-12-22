//! Shader packs: a directory holding `voxel.wgsl` (baseline tier) and
//! optionally `voxel_low.wgsl` (sky, one shadow tap, warm lamps, for entry GPUs)
//! and `voxel_high.wgsl` (shadows, volumetric light, reflections).
//! Anything missing or failing validation falls back to the built-in baseline.
//!
//! Chunk origins arrive in a read-only storage buffer at `@group(2) @binding(0)`
//! (`array<vec4<f32>>`), indexed by the vertex stage's `instance_index`; every
//! chunk is drawn with its own first instance. 动态模型的原点恒为 0，世界坐标已预烘焙进顶点。
//! `@group(2) @binding(1)` 是这些区块所在格子的摆放（`Space { now, was }` 两个 `mat4x4<f32>`，
//! 格子坐标到世界坐标，这一帧和上一帧）。静止世界恒为单位矩阵；会转动的结构不是，所以包要
//! 用 `now` 换算顶点和法线，包括 `shadow_vs`，不换算时会动的结构会画在错误的地方。
//! `shadow_vs` 不保证每帧执行（阴影图按滞回与脏标志缓存复用），高阶着色器包不应在
//! `shadow_vs` 中依赖随时间逐帧变化的顶点位移。
//! 背对相机或太阳的整组方块面不会提交。除了草叶摆动（见 `facing.rs` 的余量）和液面起伏，
//! 着色器包不能再移动顶点，否则会缺面。
//! `part_vs` 与 `part_shadow_vs` 画会动的机器部件，姿态从第 3 到 6 号顶点属性来；
//! 包可以不提供，那样机器照常显示，只是缺会动的部件。
//! `range.w` 是贴图细节偏移，超分低分辨率绘制时为负，其余时候为 0；包可以不用它。
//! 像素运动信息由渲染器自己的着色器生成，包无需输出。
use std::path::Path;

pub const BUILTIN: &str = concat!(
    include_str!("voxel.wgsl"),
    include_str!("shaders/flame_shape.wgsl"),
    include_str!("shaders/flame.wgsl")
);
/// 低档和高档由各效果的文件拼成。天空和方块着色共用，最后一个文件给出这一档自己的
/// 阴影、云和光柱。
macro_rules! shared_with {
    ($($own:literal),+) => {
        concat!(
            include_str!("shaders/frame.wgsl"),
            include_str!("shaders/sky.wgsl"),
            include_str!("shaders/surface.wgsl"),
            include_str!("shaders/flame_shape.wgsl"),
            include_str!("shaders/flame.wgsl"),
            include_str!("shaders/light.wgsl"),
            include_str!("shaders/water.wgsl"),
            $(include_str!($own)),+
        )
    };
}
pub const BUILTIN_LOW: &str = shared_with!("shaders/block_clouds.wgsl", "shaders/low.wgsl");
pub const BUILTIN_HIGH: &str = shared_with!("voxel_high.wgsl", "shaders/clouds.wgsl");
/// 最高档：形状和阴影沿用高档的，天空、云、受光和半透明换成 `shaders/top/` 里的。
pub const BUILTIN_TOP: &str = shared_with!(
    "voxel_high.wgsl",
    "shaders/clouds.wgsl",
    "shaders/top/material.wgsl",
    "shaders/top/relief.wgsl",
    "shaders/top/daylight.wgsl",
    "shaders/top/sky.wgsl",
    "shaders/top/clouds.wgsl",
    "shaders/top/shade.wgsl",
    "shaders/top/mirror.wgsl",
    "shaders/top/received.wgsl",
    "shaders/top/voxel_trace.wgsl",
    "shaders/top/reflection.wgsl",
    "shaders/top/indirect.wgsl",
    "shaders/top/contact.wgsl",
    "shaders/top/clear.wgsl",
    "shaders/top/solid.wgsl",
    "shaders/top/flame.wgsl",
    "shaders/top/lamps.wgsl",
    "shaders/top/lamps_more.wgsl",
    "shaders/top/light.wgsl",
    "shaders/top/water_body.wgsl",
    "shaders/top/water.wgsl",
    "shaders/top/water_below.wgsl",
    "shaders/top/water_echo.wgsl",
    "shaders/top/water_far.wgsl",
    "shaders/top/water_glint.wgsl",
    "shaders/top/water_mirror.wgsl",
    "shaders/top/water_planar.wgsl",
    "shaders/top/water_rain.wgsl",
    "shaders/top/water_refract.wgsl",
    "shaders/top/air.wgsl",
    "shaders/top/water_caustic.wgsl",
    "shaders/top/water_sunk.wgsl"
);
/// Entry points every pack must provide.
pub const ENTRY_POINTS: [&str; 5] = ["vs", "opaque", "translucent", "sky_vs", "sky_fs"];
/// Extra entry point the shadowed tiers must provide for the shadow pass.
pub const SHADOW_ENTRY_POINTS: [&str; 1] = ["shadow_vs"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Baseline,
    /// 入门显卡和核显：晚霞、方块云、近处阴影、暖色灯火、水面反天空。
    Low,
    High,
    /// 画质优先：先画几何和材质，再逐像素打光。单采样，要配时域抗锯齿。还在做，设置里不列。
    Top,
}

impl Tier {
    /// 阴影图的边长（纹素）和覆盖半径（格）；基础档没有阴影图。
    pub fn shadow_map(self) -> Option<(u32, f32)> {
        match self {
            Self::Baseline => None,
            Self::Low => Some((1024, 48.)),
            Self::High | Self::Top => Some((2048, super::shadow::RADIUS)),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ShaderPack {
    pub source: String,
    pub tier: Tier,
    /// Where the source came from, for logs.
    pub origin: String,
    /// 随程序带的着色器，不是资源包里的。
    builtin: bool,
}

/// 着色器包用到的渲染器功能。资源包自带的着色器不认识这些功能，一律没有。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Caps {
    /// 能写线性亮度，交给后处理做泛光、曝光和色调映射。
    pub linear: bool,
    /// 天空读预先画好的立体云图。
    pub cloud_sheet: bool,
    /// 另有一张覆盖远处的阴影图。
    pub far_shadow: bool,
    /// 半分辨率的光柱通道。
    pub shafts: bool,
    /// 不透明物体先写几何贴图，再统一打光；场景固定单采样、线性亮度。
    pub deferred: bool,
}

impl Caps {
    const HIGH: Self = Self {
        linear: true,
        cloud_sheet: true,
        far_shadow: true,
        shafts: true,
        deferred: false,
    };
    const TOP: Self = Self {
        deferred: true,
        // 光柱按雾计算，见 `air.rs`。
        shafts: false,
        ..Self::HIGH
    };
}

impl ShaderPack {
    pub fn builtin() -> Self {
        Self {
            source: BUILTIN.into(),
            tier: Tier::Baseline,
            origin: "内置基础档".into(),
            builtin: true,
        }
    }

    pub fn builtin_low() -> Self {
        Self {
            source: BUILTIN_LOW.into(),
            tier: Tier::Low,
            origin: "内置低档".into(),
            builtin: true,
        }
    }

    pub fn builtin_high() -> Self {
        Self {
            source: BUILTIN_HIGH.into(),
            tier: Tier::High,
            origin: "内置高档".into(),
            builtin: true,
        }
    }

    /// 是不是随程序带的。
    pub fn is_builtin(&self) -> bool {
        self.builtin
    }

    /// 渲染器能为这个包做哪些事。
    pub fn caps(&self) -> Caps {
        match self.tier {
            Tier::High if self.builtin => Caps::HIGH,
            Tier::Top if self.builtin => Caps::TOP,
            _ => Caps::default(),
        }
    }

    pub fn builtin_top() -> Self {
        Self {
            source: BUILTIN_TOP.into(),
            tier: Tier::Top,
            origin: "内置最高档".into(),
            builtin: true,
        }
    }

    /// Built-in pack for a tier.
    pub fn builtin_for(tier: Tier) -> Self {
        match tier {
            Tier::Baseline => Self::builtin(),
            Tier::Low => Self::builtin_low(),
            Tier::High => Self::builtin_high(),
            Tier::Top => Self::builtin_top(),
        }
    }

    /// Reads `want` from `dir`, or the baseline when that tier is missing there.
    /// 最高档的通道和着色器绑得紧，只有内置的。
    pub fn load(dir: Option<&Path>, want: Tier) -> Self {
        let Some(dir) = dir.filter(|_| want != Tier::Top) else {
            return Self::builtin_for(want);
        };
        let read = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let candidates = [
            match want {
                Tier::Baseline | Tier::Top => None,
                Tier::Low => Some(("voxel_low.wgsl", want)),
                Tier::High => Some(("voxel_high.wgsl", want)),
            },
            Some(("voxel.wgsl", Tier::Baseline)),
        ];
        for (name, tier) in candidates.into_iter().flatten() {
            if let Some(source) = read(name).filter(|s| has_entry_points(s, tier)) {
                return Self {
                    source,
                    tier,
                    origin: format!("{}/{name}", dir.display()),
                    builtin: false,
                };
            }
        }
        Self::builtin_for(want)
    }
}

pub fn has_entry_points(source: &str, tier: Tier) -> bool {
    let extra: &[&str] = if tier.shadow_map().is_some() {
        &SHADOW_ENTRY_POINTS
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
        assert!(has_entry_points(BUILTIN_LOW, Tier::Low));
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
        assert_eq!(hi.caps(), Caps::default(), "自带的高档着色器不走内置通道");
        assert_eq!(ShaderPack::builtin_high().caps(), Caps::HIGH);
    }
}
