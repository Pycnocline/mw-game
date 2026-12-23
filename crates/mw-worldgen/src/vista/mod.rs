//! 光影验收用的八处固定景观。每处是一个生成器预设，地形、水面、植被和树只由坐标决定，
//! 几百格外也是真方块；房屋、灯和机位由 `mw-showcase` 另外摆放。
//!
//! 观景方向朝西（日落的方向），只有晨雾里的河湾朝东，迎着早晨的太阳。景观内部用本地坐标：`u` 向右，`v` 向前，原点是机位。

use crate::access::{ChunkAccess, SIZE};
use crate::climate::LatticeClimate;
use crate::decor::Flora;
use crate::generator::{GenCtx, Stage, WorldGen};
use crate::hash::{below, hash2};
use crate::land::Surface;
use crate::ores::ScatteredDeposits;
use crate::palette::{BlockId, Palette};
use crate::terrain::HeightSource;

mod cover;
mod land;
mod tree;
mod view;

pub use view::View;

/// 水面最高一格的 y。
pub const VISTA_SEA: i64 = crate::terrain::SEA_LEVEL;

/// 预设名的前缀，后面接 [`Vista::slug`]。
const PREFIX: &str = "vista-";

/// 一处景观。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Vista {
    /// 灯下暗室：崖边高台，屋外是夜空和低处的水。
    LampRoom,
    /// 水边灯笼：两层水面，岸上一圈高草。
    LanternPond,
    /// 金云小村：起伏草地，远处四道山脊。
    GoldenVillage,
    /// 红色海岬：右侧长满花穗的山坡，左侧是海和礁石。
    RedHeadland,
    /// 雨中河谷：近处亮草坡，谷里有湖和成片的林子。
    RainValley,
    /// 逆光草地：左侧树墙，前方草地断在天边。
    DawnMeadow,
    /// 晨雾河湾：俯瞰河流、草滩和小丘。
    MistyRiver,
    /// 月夜海湾：右侧石崖，海上有孤石。
    MoonCove,
}

impl Vista {
    /// 全部景观。
    pub const ALL: [Vista; 8] = [
        Vista::LampRoom,
        Vista::LanternPond,
        Vista::GoldenVillage,
        Vista::RedHeadland,
        Vista::RainValley,
        Vista::DawnMeadow,
        Vista::MistyRiver,
        Vista::MoonCove,
    ];

    /// 稳定标识，用于文件名和预设名。
    pub fn slug(self) -> &'static str {
        match self {
            Vista::LampRoom => "lamp-room",
            Vista::LanternPond => "lantern-pond",
            Vista::GoldenVillage => "golden-village",
            Vista::RedHeadland => "red-headland",
            Vista::RainValley => "rain-valley",
            Vista::DawnMeadow => "dawn-meadow",
            Vista::MistyRiver => "misty-river",
            Vista::MoonCove => "moon-cove",
        }
    }

    /// 存档里钉选的预设名。
    pub fn preset(self) -> String {
        format!("{PREFIX}{}", self.slug())
    }

    /// 由预设名找回景观；不是景观预设时为 `None`。
    pub fn from_preset(name: &str) -> Option<Self> {
        let slug = name.strip_prefix(PREFIX)?;
        Self::ALL.into_iter().find(|v| v.slug() == slug)
    }

    /// 本地坐标换成世界坐标（x，z）。
    pub fn to_world(self, u: i64, v: i64) -> (i64, i64) {
        match self.heading() {
            Heading::East => (v, u),
            Heading::South => (-u, v),
            Heading::West => (-v, -u),
        }
    }

    /// 世界坐标 `(x, z)` 在景观里的 `(u, v)`，与 [`Self::to_world`] 互逆。
    fn to_local(self, x: i64, z: i64) -> (i64, i64) {
        match self.heading() {
            Heading::East => (z, x),
            Heading::South => (-x, z),
            Heading::West => (-z, -x),
        }
    }

    fn heading(self) -> Heading {
        match self {
            Vista::MistyRiver => Heading::East,
            // 月亮从东南升起，在正前方的左边：朝海的崖面侧着受光，背海的一面是暗的。
            Vista::MoonCove => Heading::South,
            _ => Heading::West,
        }
    }

    /// 本地坐标处最高的实心方块。
    pub fn ground(self, u: i64, v: i64) -> i64 {
        land::column(self, u, v).top
    }

    /// 建一个只含这处景观的生成器；种子只影响存档标识，不改变景观。
    pub fn generator(self, seed: i64, palette: Palette) -> WorldGen {
        let deposits = ScatteredDeposits::native_default(&palette);
        WorldGen {
            seed,
            palette,
            height: Box::new(self),
            climate: Box::new(LatticeClimate::default()),
            deposits: Box::new(deposits),
            stages: vec![Box::new(self)],
            columns: Default::default(),
        }
    }
}

/// 景观的正前方朝哪边。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Heading {
    East,
    South,
    West,
}

/// 地表材料。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Ground {
    Grass,
    Stone,
    Sand,
    /// 裸露的泥土，不长草；下雨时积水反光。
    Soil,
    /// 浅色的石灰岩。
    Pale,
}

/// 一列的样子。
#[derive(Clone, Copy, Debug)]
struct Column {
    /// 最高实心方块。
    top: i64,
    ground: Ground,
    /// 水面所在格；低于它的空格都是水。
    water: Option<i64>,
}

/// 景观自己的随机数，同一处景观处处一致。
fn roll(purpose: u32, u: i64, v: i64) -> u64 {
    hash2(0x7A11, 0x900 + purpose, u, v)
}

impl HeightSource for Vista {
    fn surface(&self, _seed: i64, x: i64, z: i64) -> i64 {
        let (u, v) = self.to_local(x, z);
        self.ground(u, v)
    }
}

impl Vista {
    /// 草地用哪种地表方块，草的颜色跟着它走。
    fn turf(self, p: &Palette) -> BlockId {
        match self {
            Vista::MistyRiver => p.land.surface(Surface::Golden),
            _ => p.grass,
        }
    }

    /// 地面上长的植物。
    fn plant(self, u: i64, v: i64) -> Option<Flora> {
        let mut left = below(roll(1, u, v), 1000) as i64;
        cover::cover(self, u, v).iter().find_map(|&(flora, share)| {
            left -= share;
            (left < 0).then_some(flora)
        })
    }
}

impl Stage for Vista {
    fn name(&self) -> &'static str {
        "vista"
    }

    fn apply(&self, ctx: &GenCtx, chunk: &mut dyn ChunkAccess) {
        let (ox, oy, oz) = chunk.origin();
        let p = ctx.palette;
        for z in oz..oz + SIZE {
            for x in ox..ox + SIZE {
                let (u, v) = self.to_local(x, z);
                let c = land::column(*self, u, v);
                let (cap, fill) = match c.ground {
                    Ground::Grass => (self.turf(p), p.dirt),
                    Ground::Stone => (p.stone, p.stone),
                    Ground::Sand => (p.sand, p.sand),
                    Ground::Soil => (p.dirt, p.dirt),
                    Ground::Pale => (p.decor.limestone, p.decor.limestone),
                };
                for y in oy..(oy + SIZE).min(c.top + 1) {
                    let b = match y {
                        _ if y <= 0 => p.bedrock,
                        _ if y < c.top - 3 => p.stone,
                        _ if y < c.top => fill,
                        _ => cap,
                    };
                    chunk.set(x, y, z, b);
                }
                let level = c.water.unwrap_or(c.top);
                for y in oy.max(c.top + 1)..(oy + SIZE).min(level + 1) {
                    chunk.set(x, y, z, p.water);
                }
                let above = c.top + 1;
                let dry = level <= c.top && c.ground == Ground::Grass;
                if dry && (oy..oy + SIZE).contains(&above) {
                    if let Some(f) = self.plant(u, v) {
                        chunk.set(x, above, z, p.decor.flora(f));
                    }
                }
            }
        }
        tree::grow(*self, p, chunk);
    }
}

#[cfg(test)]
mod tests;
