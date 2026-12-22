//! 资源包里只影响画面的两个材质数值：透光和发光。

use serde_json::Value;

/// How light passes through a block and how strongly its glowing texels shine.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    /// Share of sunlight that comes out on the far side, 0..=1.
    pub translucency: f32,
    /// Multiplier on the surface map's glow mask, 0..=64.
    pub emission: f32,
}

impl Glow {
    /// The pack's own numbers, or the defaults: plants let half of the light through,
    /// blocks that light the world glow at strength 1.
    pub(super) fn new(
        translucency: Option<f32>,
        emission: Option<f32>,
        plant: bool,
        lights: bool,
    ) -> Self {
        Self {
            translucency: translucency.unwrap_or(if plant { 0.5 } else { 0. }),
            emission: emission.unwrap_or(if lights { 1. } else { 0. }),
        }
    }

    /// The stronger of each number, for a texture shared by several blocks.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self {
            translucency: self.translucency.max(other.translucency),
            emission: self.emission.max(other.emission),
        }
    }
}

/// Textures named by the multi-box model. Template parameters mix names and numbers, so
/// this may include words that are not textures; looking those up finds nothing.
pub(super) fn model_textures(arm: Option<String>, parts: Option<&Value>) -> Vec<String> {
    fn walk(v: &Value, out: &mut Vec<String>) {
        match v {
            Value::String(s) => out.push(s.clone()),
            Value::Array(a) => a.iter().for_each(|v| walk(v, out)),
            Value::Object(o) => o.values().for_each(|v| walk(v, out)),
            _ => {}
        }
    }
    let mut out: Vec<String> = arm.into_iter().collect();
    if let Some(parts) = parts {
        walk(parts, &mut out);
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::voxel::resource::parse_blocks;

    #[test]
    fn plants_transmit_and_lights_glow_by_default() {
        let b = parse_blocks(
            r##"{"blocks":{
            "fern":{"model":"cross","texture":"fern"},
            "torch":{"model":"cross","texture":"torch","light":{"level":14}},
            "leaves":{"faces":{"all":"l"},"bushy":{"texture":"clump"}},
            "screen":{"faces":{"all":"s"},"emission":0.35,
                "parts":{"boxes":[{"faces":{"all":"glass"},"from":[0,0,0],"to":[1,1,1]}]}},
            "wax":{"faces":{"all":"w"},"translucency":0.2}}}"##,
        )
        .unwrap();
        let glow = |n: &str| (b[n].glow.translucency, b[n].glow.emission);
        assert_eq!(glow("fern"), (0.5, 0.));
        assert_eq!(glow("torch"), (0., 1.));
        assert_eq!(glow("leaves"), (0.5, 0.));
        assert_eq!(glow("screen"), (0., 0.35));
        assert_eq!(glow("wax"), (0.2, 0.));
        assert_eq!(b["screen"].model_textures, ["glass"]);
    }
}
