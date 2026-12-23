//! 灯具规则（后期）：吸顶灯、探照灯、荧光灯、路灯、灯带、生长灯、紫外灯的耗能与亮度，
//! 探照灯的光束范围与模式，燃料探照灯的燃料与灯纱罩耗损，以及灯泡、灯丝、镜片的部件关系。
//!
//! 纯逻辑、整数运算，只依赖调用方传入的游戏时间（毫秒）和坐标：
//! 耗能按“累计开灯毫秒”计算，与更新频率无关。说明列没有给出的数值一律返回 `None`，不编造。

use mw_coord::{coord, Coord};

/// 方块坐标。
pub type Pos = (Coord, Coord, Coord);

/// 吸顶灯亮度（点光源）。
pub const CEILING_BRIGHTNESS: u8 = 15;
/// 吸顶灯每秒耗能。
pub const CEILING_POWER_PER_SEC: u32 = 1;
/// 电动探照灯每秒耗能。
pub const FLOODLIGHT_POWER_PER_SEC: u32 = 5;
/// 探照灯光束长度，单位格。
pub const BEAM_LENGTH: i32 = 32;
/// 探照灯光束截面边长，单位格（3×3）。
pub const BEAM_WIDTH: i32 = 3;

/// 本组的发光方块与燃料探照灯。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lamp {
    /// 吸顶灯。
    Ceiling,
    /// 路灯。
    Post,
    /// 灯带。
    Strip,
    /// 电动探照灯。
    Floodlight,
    /// 燃料探照灯，不耗电。
    FloodlightFuel,
    /// 荧光灯管。
    FluorescentTube,
    /// 荧光灯板。
    FluorescentPanel,
    /// 植物生长灯。
    Grow,
    /// 紫外灯。
    Uv,
}

impl Lamp {
    /// 全部灯具。
    pub const ALL: [Lamp; 9] = [
        Lamp::Ceiling,
        Lamp::Post,
        Lamp::Strip,
        Lamp::Floodlight,
        Lamp::FloodlightFuel,
        Lamp::FluorescentTube,
        Lamp::FluorescentPanel,
        Lamp::Grow,
        Lamp::Uv,
    ];

    /// 登记册里的标识。
    pub fn key(self) -> &'static str {
        match self {
            Lamp::Ceiling => "base:ceiling_lamp",
            Lamp::Post => "base:lamp_post",
            Lamp::Strip => "base:strip_light",
            Lamp::Floodlight => "base:floodlight",
            Lamp::FloodlightFuel => "base:floodlight_fuel",
            Lamp::FluorescentTube => "base:fluorescent_tube",
            Lamp::FluorescentPanel => "base:fluorescent_panel",
            Lamp::Grow => "base:grow_lamp",
            Lamp::Uv => "base:uv_lamp",
        }
    }

    /// 由标识反查灯具。
    pub fn from_key(key: &str) -> Option<Lamp> {
        Self::ALL.into_iter().find(|l| l.key() == key)
    }

    /// 每秒耗能；燃料探照灯为 0，说明列没给数的返回 `None`（荧光灯“比吸顶灯省电”，数值待设计）。
    pub fn power_per_sec(self) -> Option<u32> {
        match self {
            Lamp::Ceiling => Some(CEILING_POWER_PER_SEC),
            Lamp::Floodlight => Some(FLOODLIGHT_POWER_PER_SEC),
            Lamp::FloodlightFuel => Some(0),
            _ => None,
        }
    }

    /// 亮度；只有吸顶灯给出数值（15），其余待设计。
    pub fn brightness(self) -> Option<u8> {
        (self == Lamp::Ceiling).then_some(CEILING_BRIGHTNESS)
    }

    /// 是否占用顶灯槽位：吸顶灯与两款荧光灯同一套槽位规则。
    pub fn is_ceiling_slot(self) -> bool {
        matches!(
            self,
            Lamp::Ceiling | Lamp::FluorescentTube | Lamp::FluorescentPanel
        )
    }

    /// 开灯 `on_ms` 毫秒累计消耗的能量（向下取整）。
    /// 传累计开灯时间而非每帧增量，则任意更新频率结果一致；`None` 表示耗能未定。
    pub fn energy_used(self, on_ms: u64) -> Option<u64> {
        self.power_per_sec().map(|p| u64::from(p) * on_ms / 1000)
    }

    /// 能量足够时是否发光：燃料探照灯不看电，其余看是否通电。
    pub fn is_lit(self, powered: bool) -> bool {
        self == Lamp::FloodlightFuel || powered
    }

    /// 是否提供与白天等效的植物光照（生长灯，需通电）。
    pub fn gives_daylight_to_plants(self, powered: bool) -> bool {
        self == Lamp::Grow && powered
    }

    /// 是否能显出紫外涂料写的标记（紫外灯，需通电）。
    pub fn reveals_uv_marks(self, powered: bool) -> bool {
        self == Lamp::Uv && powered
    }
}

/// 探照灯朝向，六个轴向。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facing {
    /// +x。
    East,
    /// -x。
    West,
    /// +y（向上）。
    Up,
    /// -y（向下）。
    Down,
    /// +z。
    South,
    /// -z。
    North,
}

impl Facing {
    /// 朝向的单位向量。
    pub fn dir(self) -> Pos {
        match self {
            Facing::East => (1, 0, 0),
            Facing::West => (-1, 0, 0),
            Facing::Up => (0, 1, 0),
            Facing::Down => (0, -1, 0),
            Facing::South => (0, 0, 1),
            Facing::North => (0, 0, -1),
        }
    }
}

/// 探照灯模式（`base:ui_floodlight_mode`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    /// 直射：32 格长、3×3 截面。
    Direct,
    /// 窄锥，几何待设计。
    NarrowCone,
    /// 宽锥，几何待设计。
    WideCone,
}

impl Mode {
    /// 数据条目里的模式名。
    pub fn name(self) -> &'static str {
        match self {
            Mode::Direct => "direct",
            Mode::NarrowCone => "narrow_cone",
            Mode::WideCone => "wide_cone",
        }
    }
}

/// 一台探照灯的设置：朝向、模式、信号反相。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Beam {
    /// 朝向。
    pub facing: Facing,
    /// 模式。
    pub mode: Mode,
    /// 信号反相开关。
    pub invert: bool,
}

impl Beam {
    /// 是否开灯：没有接信号线（`None`）时只看通电；接了信号则信号为真时亮，反相后信号为假时亮。
    pub fn is_on(&self, powered: bool, signal: Option<bool>) -> bool {
        powered && signal.is_none_or(|s| s != self.invert)
    }

    /// 被照亮的格子；只有直射模式有确定几何（自灯前一格起 32 格，3×3 截面），锥形返回 `None`。
    pub fn lit_cells(&self, origin: Pos) -> Option<Vec<Pos>> {
        if self.mode != Mode::Direct {
            return None;
        }
        let (dx, dy, dz) = self.facing.dir();
        let mut out = Vec::with_capacity((BEAM_LENGTH * BEAM_WIDTH * BEAM_WIDTH) as usize);
        for step in 1..=BEAM_LENGTH {
            for a in -1..=1 {
                for b in -1..=1 {
                    // 垂直于朝向的两个轴上做 -1..=1 偏移。
                    let off = if dx != 0 {
                        (0, a, b)
                    } else if dy != 0 {
                        (a, 0, b)
                    } else {
                        (a, b, 0)
                    };
                    out.push((
                        origin.0 + dx * coord(step) + off.0,
                        origin.1 + dy * coord(step) + off.1,
                        origin.2 + dz * coord(step) + off.2,
                    ));
                }
            }
        }
        Some(out)
    }
}

/// 燃料探照灯的状态：罐内燃料与灯纱罩剩余，均以可燃烧毫秒计（容量与耗损速率待设计，由调用方给出）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FuelLamp {
    /// 罐内剩余燃烧毫秒。
    pub fuel_ms: u64,
    /// 灯纱罩剩余燃烧毫秒；耗尽后需更换。
    pub mantle_ms: u64,
}

impl FuelLamp {
    /// 是否亮着：燃料和灯纱罩都有剩余。
    pub fn is_lit(&self) -> bool {
        self.fuel_ms > 0 && self.mantle_ms > 0
    }

    /// 推进 `dt_ms` 游戏毫秒，返回实际燃烧的毫秒数；燃料烧完熄灭，灯纱罩只在亮着时耗损。
    pub fn burn(&mut self, dt_ms: u64) -> u64 {
        let burned = dt_ms.min(self.fuel_ms).min(self.mantle_ms);
        self.fuel_ms -= burned;
        self.mantle_ms -= burned;
        burned
    }
}

/// 灯泡：灯丝加玻璃壳（灯泡配方改为灯丝加玻璃壳）。
pub const BULB_PARTS: [&str; 2] = ["base:filament", "base:glass"];
/// 使用灯泡作发光部件的灯具。
pub const BULB_USERS: [Lamp; 2] = [Lamp::Ceiling, Lamp::Post];
/// 镜片由玻璃磨制。
pub const LENS_SOURCE: &str = "base:glass";
