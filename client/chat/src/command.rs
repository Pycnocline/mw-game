//! 解析后的命令。只描述意图，不含执行方式。

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GameMode {
    Survival,
    Creative,
}

/// 饮食强度，对应饮食规则的三档预设。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DietLevel {
    Relaxed,
    Standard,
    Strict,
}

/// 坐标分量：绝对值，或相对当前位置的偏移（命令里写 `~` 或 `~3`）。
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Coord {
    Abs(f64),
    Rel(f64),
}

impl Coord {
    /// 以 `base` 为当前位置求出绝对值。
    pub fn resolve(self, base: f64) -> f64 {
        match self {
            Self::Abs(v) => v,
            Self::Rel(d) => base + d,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TpTarget {
    Coords([Coord; 3]),
    Spawn,
    Home,
    /// 按名字传送到路标。
    Waypoint(String),
}

/// 时间用 24 小时制：0 点午夜，6 点日出，12 点正午，18 点日落。
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TimeValue(pub f32);

impl TimeValue {
    pub const SUNRISE: Self = Self(6.0);
    pub const DAY: Self = Self(8.0);
    pub const NOON: Self = Self(12.0);
    pub const SUNSET: Self = Self(18.0);
    pub const NIGHT: Self = Self(20.0);
    pub const MIDNIGHT: Self = Self(0.0);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TimeOp {
    Set(TimeValue),
    /// 向后拨若干小时。
    Add(f32),
    Query,
    /// 停住或恢复时间流逝。
    Freeze(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub enum WaypointOp {
    Add(String),
    Remove(String),
    List,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Command {
    Help(Option<String>),
    Gamemode(GameMode),
    Tp(TpTarget),
    SetHome,
    Time(TimeOp),
    /// 切换天气（短名或 `namespace:path`）。
    Weather(String),
    Give {
        item: String,
        count: u32,
    },
    Clear,
    /// `None` 为切换。
    Fly(Option<bool>),
    /// 移动速度倍率。
    Speed(f32),
    Pos,
    Seed,
    /// 开关作弊：打开后生存模式也能用 /give、/clear 和飞行。`None` 为切换。
    Cheats(Option<bool>),
    /// 打开或关闭全屏地图。
    Map,
    /// `None` 为切换小地图。
    Minimap(Option<bool>),
    Waypoint(WaypointOp),
    /// 动作消息：`* 名字 文本`。
    Me(String),
    ClearChat,
    /// 自杀，走死亡流程（需要作弊开关或创造模式）。
    Kill,
    /// 回血：不带数就回满。
    Heal(Option<u32>),
    /// 把当前位置设为重生点。
    Spawnpoint,
    /// 查看或设置饮食强度。`None` 为查看。
    Diet(Option<DietLevel>),
}
