//! 会发声的事件与材质类别。

/// 方块的材质类别，决定脚步、挖掘、放置的音色。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Surface {
    Stone,
    Dirt,
    Grass,
    Sand,
    Wood,
    Metal,
    Glass,
    Water,
}

impl Surface {
    pub fn key(self) -> &'static str {
        match self {
            Self::Stone => "stone",
            Self::Dirt => "dirt",
            Self::Grass => "grass",
            Self::Sand => "sand",
            Self::Wood => "wood",
            Self::Metal => "metal",
            Self::Glass => "glass",
            Self::Water => "water",
        }
    }
}

/// 按方块名判断材质：先识别真实流体与生态地表，再按 `_` 分词匹配，避免 `"boreal"` 误判为矿石、
/// `"fluid_pipe"` 误判为水或 `"sandstone"` 误判为沙。认不出的当石头。
pub fn surface_of(block_name: &str) -> Surface {
    let n = block_name.rsplit(':').next().unwrap_or(block_name);
    if n == "water"
        || n.starts_with("water_flow")
        || n == "lava"
        || n.starts_with("lava_flow")
        || n.starts_with("fluid_source")
        || n.starts_with("fluid_flow")
    {
        return Surface::Water;
    }
    let has = |words: &[&str]| n.split('_').any(|tok| words.contains(&tok));
    if n.starts_with("biome_surface_") {
        return if has(&["gravel"]) {
            Surface::Sand
        } else if has(&["riverbank", "wetland"]) {
            Surface::Dirt
        } else {
            Surface::Grass
        };
    }
    if has(&["glass", "ice", "crystal", "pane"]) {
        Surface::Glass
    } else if has(&[
        "grass", "leaves", "leaf", "snow", "fern", "bush", "bloom", "flower", "reed", "vine",
        "cactus", "shroom", "flora", "hay", "straw",
    ]) || (has(&["moss"]) && !has(&["stone"]))
    {
        Surface::Grass
    } else if has(&[
        "dirt", "mud", "clay", "soil", "silt", "loam", "humus", "peat", "farmland", "topsoil",
        "podzol",
    ]) {
        Surface::Dirt
    } else if has(&["sand", "gravel"]) {
        Surface::Sand
    } else if has(&[
        "ore",
        "iron",
        "copper",
        "bronze",
        "steel",
        "gold",
        "silver",
        "tin",
        "zinc",
        "nickel",
        "lead",
        "brass",
        "alloy",
        "titanium",
        "aluminum",
        "chromium",
        "tungsten",
        "metal",
        "machine",
        "cable",
        "pipe",
        "wire",
        "conduit",
        "tank",
        "casing",
        "generator",
        "press",
        "assembler",
        "crusher",
        "reactor",
        "battery",
        "turbine",
        "anvil",
        "bell",
        "horn",
        "siren",
        "valve",
        "pump",
        "motor",
        "hopper",
        "chute",
        "rail",
        "grate",
        "hatch",
        "port",
        "busbar",
        "coil",
        "rotor",
        "airlock",
        "bars",
        "shutter",
    ]) || (has(&["boiler"]) && !has(&["brick"]))
    {
        Surface::Metal
    } else if has(&[
        "wood",
        "wooden",
        "log",
        "plank",
        "planks",
        "timber",
        "bark",
        "chest",
        "bench",
        "workbench",
        "crate",
        "barrel",
        "boardwalk",
        "shelf",
        "table",
        "desk",
        "fence",
        "door",
        "ladder",
        "bookshelf",
        "apiary",
    ]) {
        Surface::Wood
    } else {
        Surface::Stone
    }
}

/// 游戏里会发声的事件。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Sound {
    Step(Surface),
    Dig(Surface),
    Break(Surface),
    Place(Surface),
    Land,
    Splash,
    SplashOut,
    Swim,
    Hurt,
    Drown,
    Death,
    Eat,
    /// 主确认界面点击音。
    Click,
    /// 返回、取消或关闭界面的下行轻敲。
    ClickBack,
    /// 切换页签的轻脆点击音。
    ClickTab,
    /// 开关切换的弹性点击音（可通过音高区分开/关）。
    ClickToggle,
    /// 禁用或锁定操作的低沉双敲提示音。
    ClickDenied,
    /// 滑条刻度的轻量微响。
    ClickTick,
    /// 雨点：一小段噪声，下雨时持续补播。
    Rain,
    /// 雷声：远处的低频轰鸣。
    Thunder,
    /// 蜂鸣器：高低两声的提示音，鸣响时间隔重复。
    Horn,
    /// 青铜钟：一声长长的余音。
    Bell,
    /// 汽轮机的嗡鸣：一段首尾能叠着接上的低音，运转时持续补播，音高随转速。
    Turbine,
    /// 爆炸，听者附近：低沉有力，带碎石。
    Blast,
    /// 远处的爆炸：只剩发闷的轰响。
    BlastFar,
}

impl Sound {
    /// 资源包里的音效名，如 `step.stone`。
    pub fn key(self) -> String {
        match self {
            Self::Step(s) => format!("step.{}", s.key()),
            Self::Dig(s) => format!("dig.{}", s.key()),
            Self::Break(s) => format!("break.{}", s.key()),
            Self::Place(s) => format!("place.{}", s.key()),
            Self::Land => "land".into(),
            Self::Splash => "splash".into(),
            Self::SplashOut => "splash_out".into(),
            Self::Swim => "swim".into(),
            Self::Hurt => "hurt".into(),
            Self::Drown => "drown".into(),
            Self::Death => "death".into(),
            Self::Eat => "eat".into(),
            Self::Click => "click".into(),
            Self::ClickBack => "click.back".into(),
            Self::ClickTab => "click.tab".into(),
            Self::ClickToggle => "click.toggle".into(),
            Self::ClickDenied => "click.denied".into(),
            Self::ClickTick => "click.tick".into(),
            Self::Rain => "rain".into(),
            Self::Thunder => "thunder".into(),
            Self::Horn => "horn".into(),
            Self::Bell => "bell".into(),
            Self::Turbine => "turbine".into(),
            Self::Blast => "blast.near".into(),
            Self::BlastFar => "blast.far".into(),
        }
    }

    /// 规范化的命名空间音效 ID，如 `base:step.stone`。
    pub fn id(self) -> String {
        format!("base:{}", self.key())
    }

    /// 混音分类，分别有自己的音量。
    pub fn category(self) -> crate::Category {
        match self {
            Self::Step(_) | Self::Land | Self::Splash | Self::SplashOut | Self::Swim => {
                crate::Category::Movement
            }
            Self::Dig(_)
            | Self::Break(_)
            | Self::Place(_)
            | Self::Horn
            | Self::Bell
            | Self::Turbine
            | Self::Blast
            | Self::BlastFar => crate::Category::Blocks,
            Self::Hurt | Self::Drown | Self::Death | Self::Eat => crate::Category::Player,
            Self::Click
            | Self::ClickBack
            | Self::ClickTab
            | Self::ClickToggle
            | Self::ClickDenied
            | Self::ClickTick => crate::Category::Ui,
            Self::Rain | Self::Thunder => crate::Category::Ambient,
        }
    }

    /// 对应的六通道混音分类。
    pub fn channel(self) -> crate::Channel {
        self.category().channel()
    }
}

/// 一次发声请求：什么声音、在哪、多大声、音高。位置为 `None` 是不分方位的（界面、自己的受伤）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cue {
    pub sound: Sound,
    pub at: Option<[f32; 3]>,
    pub volume: f32,
    pub pitch: f32,
}

impl Cue {
    pub fn new(sound: Sound) -> Self {
        Self {
            sound,
            at: None,
            volume: 1.0,
            pitch: 1.0,
        }
    }

    pub fn at(mut self, at: [f32; 3]) -> Self {
        self.at = Some(at);
        self
    }

    pub fn volume(mut self, v: f32) -> Self {
        self.volume = v;
        self
    }

    pub fn pitch(mut self, p: f32) -> Self {
        self.pitch = p;
        self
    }
}
