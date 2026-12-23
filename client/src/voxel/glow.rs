//! 资源包里只影响画面的几个材质数值：透光、发光和渗不渗水。

use serde::Deserialize;
use serde_json::Value;

/// The numbers as a block writes them, all optional.
#[derive(Deserialize)]
pub(super) struct RawGlow {
    translucency: Option<f32>,
    emission: Option<f32>,
    soaks: Option<Soaks>,
    inside: Option<RawInside>,
}

#[derive(Deserialize)]
struct RawInside {
    tint: Tint,
    #[serde(default)]
    cloudy: f32,
}

/// Ground that takes rain in instead of holding it on top.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Soaks {
    /// Rain stays on the surface and gathers in puddles.
    #[default]
    No,
    /// Loose grains: only darker when wet.
    Sand,
    /// Threads hold a broken film of water that shines towards a low sun.
    Cloth,
    /// Grass: damp all over, with water standing between the blades on level ground.
    Turf,
}

/// `#rrggbb`.
#[derive(Clone, Copy, Deserialize)]
#[serde(try_from = "String")]
struct Tint([u8; 3]);

impl TryFrom<String> for Tint {
    type Error = String;

    fn try_from(text: String) -> Result<Self, String> {
        let digits = text.strip_prefix('#').filter(|d| d.len() == 6);
        let value = digits.and_then(|d| u32::from_str_radix(d, 16).ok());
        let [_, r, g, b] = value
            .ok_or_else(|| format!("颜色应写成 #rrggbb：{text}"))?
            .to_be_bytes();
        Ok(Self([r, g, b]))
    }
}

/// What light meets inside a see-through block.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Inside {
    /// Display colour of white light after one block of it.
    pub tint: [u8; 3],
    /// Share of light scattered on the way through one block, 255 for all of it.
    pub cloudy: u8,
}

/// How light passes through a block, how strongly its glowing texels shine and how it takes rain.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Glow {
    /// Share of sunlight that comes out on the far side, 0..=1.
    pub translucency: f32,
    /// Multiplier on the surface map's glow mask, 0..=64.
    pub emission: f32,
    /// What rain does to the surface.
    pub soaks: Soaks,
    /// Set for blocks with a thick clear body, such as ice.
    pub inside: Option<Inside>,
}

impl Glow {
    /// The pack's own numbers, or the defaults: plants let half of the light through,
    /// blocks that light the world glow at strength 1, ground with grass on it soaks up rain.
    pub(super) fn new(raw: &RawGlow, plant: bool, lights: bool, grassy: bool) -> Self {
        Self {
            translucency: raw.translucency.unwrap_or(if plant { 0.5 } else { 0. }),
            emission: raw.emission.unwrap_or(if lights { 1. } else { 0. }),
            soaks: raw
                .soaks
                .unwrap_or(if grassy { Soaks::Turf } else { Soaks::No }),
            inside: raw.inside.as_ref().map(|i| Inside {
                tint: i.tint.0,
                cloudy: (i.cloudy.clamp(0., 1.) * 255.).round() as u8,
            }),
        }
    }

    /// The stronger of each number, for a texture shared by several blocks.
    #[must_use]
    pub fn max(self, other: Self) -> Self {
        Self {
            translucency: self.translucency.max(other.translucency),
            emission: self.emission.max(other.emission),
            soaks: self.soaks.max(other.soaks),
            inside: self.inside.or(other.inside),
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
    fn a_clear_body_reads_its_colour_and_haze() {
        let read = |inside: &str| {
            let block =
                format!(r##"{{"blocks":{{"ice":{{"faces":{{"all":"i"}},"inside":{inside}}}}}}}"##);
            parse_blocks(&block).map(|b| b["ice"].glow.inside)
        };
        let ice = read(r##"{"tint":"#dcf3fa","cloudy":0.2}"##)
            .unwrap()
            .unwrap();
        assert_eq!((ice.tint, ice.cloudy), ([0xdc, 0xf3, 0xfa], 51));
        assert!(read(r##"{"tint":"blue"}"##).is_err());
    }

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
