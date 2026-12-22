//! 资源名归到用途。新资源没登记时算“其他”，报告会把它的名字列出来，照着补一行即可。

/// 用途的稳定名字，按报告里的顺序。
pub(super) const GROUPS: [&str; 13] = [
    "chunk_opaque",
    "chunk_translucent",
    "scene_samples",
    "depth",
    "shadow",
    "fixed_shadow",
    "effects",
    "textures",
    "dynamic",
    "draw_lists",
    "hud",
    "lab",
    OTHER,
];

pub(super) const OTHER: &str = "other";

/// 资源名所属的用途。
pub(super) fn group_of(label: &str) -> &'static str {
    match label {
        "opaque vertex page" | "chunk quad indices" => "chunk_opaque",
        "translucent vertex page" => "chunk_translucent",
        "scene samples" => "scene_samples",
        "scene depth" => "depth",
        "voxel shadow map" | "voxel still shadow map" | "voxel far shadow map" => "shadow",
        // 没有区块时才用得上的固定 2048² 阴影图。
        "sunlight" => "fixed_shadow",
        "scene" | "geometry layer" | "motion" | "reactive" | "upscaled" | "glow" | "shafts"
        | "half air" | "look" | "exposure" | "behind water" | "depth behind water" => "effects",
        "tiles" => "textures",
        "chunk origins" | "voxel globals" | "voxel lens" | "daylight" | "camera" => "draw_lists",
        "players" | "unit cube" | "voxel instances" => "dynamic",
        _ => prefixed(label),
    }
}

fn prefixed(label: &str) -> &'static str {
    let starts = |names: &[&str]| names.iter().any(|n| label.starts_with(n));
    if label.ends_with(" indirect") {
        "draw_lists"
    } else if starts(&["egui", "hud"]) {
        "hud"
    } else if starts(&[
        "cloud", "upscale", "dilate", "post", "rain", "sky ", "air ", "wave",
    ]) {
        "effects"
    } else if starts(&["voxel grid", "lab ", "radiance", "horizon", "occlusion"]) {
        "lab"
    } else if starts(&["dynamic"]) {
        "dynamic"
    } else {
        OTHER
    }
}
