//! 解析后的命令。只描述意图，不含执行方式。

pub use mw_cheats::{Cheat, GameMode, RingCmd};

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
    /// 在指定格放一个方块；坐标可用 `~` 相对执行者所在格。
    SetBlock {
        at: [Coord; 3],
        block: String,
    },
    /// `None` 为切换。
    Fly(Option<bool>),
    /// 移动速度倍率。
    Speed(f32),
    /// 重力手感：`Some(true)` 是旧的 32，`Some(false)` 是现行的 20，`None` 为切换。
    Gravity(Option<bool>),
    /// 连锁爆炸每秒往外传多少格。
    TntSpeed(u16),
    Pos,
    Seed,
    /// 开关作弊：打开后生存模式也能用 /give、/clear 和飞行。`None` 为切换。
    Cheats(Option<bool>),
    /// 打开或关闭全屏地图。
    Map,
    /// `None` 为切换小地图。
    Minimap(Option<bool>),
    Waypoint(WaypointOp),
    /// 列出巨构停靠点；带序号时传送过去。
    Dock(Option<u32>),
    /// 动作消息：`* 名字 文本`。
    Me(String),
    ClearChat,
    /// 自杀，走死亡流程（需要作弊开关或创造模式）。
    Kill,
    /// 回血：不带数就回满。
    Heal(Option<u32>),
    /// 把当前位置设为重生点。
    Spawnpoint,
    /// 查看饮食状态。
    Diet,
    /// 换到指定维度，不存在就创建；`None` 列出维度。名字没写命名空间时由执行方补 `base:`。
    Dim(Option<String>),
    /// 可以走上去的大环。
    Ring(RingOp),
    /// 在北边搭一辆现成的载具；`None` 列出有哪几种。
    Vehicle(Option<String>),
    /// 区域体素编辑命令（`//...` 或 `/edit ...`）。
    Edit(crate::edit::EditCmd),
    /// `//export 名` 把选区存成长方体清单，`//import 名` 读回蓝图。
    Boxlist {
        import: bool,
        name: String,
    },
    /// 强制加载票据管理命令（`/forceload add|remove|list|query`）。
    Forceload(crate::forceload::ForceloadOp),
}

/// `/ring` 要做什么。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RingOp {
    /// 在北边放一座。
    Build,
    /// 传送到最近一座的内侧。
    Go,
    /// 拆掉当前维度的全部大环。
    Clear,
}

impl Command {
    /// 命令在 [`crate::SPECS`] 里的名字。
    pub fn name(&self) -> &'static str {
        match self {
            Self::Help(_) => "help",
            Self::Gamemode(_) => "gamemode",
            // 回出生点和回家是人人可用的 /spawn、/home，只有任意坐标与路标传送需要权限。
            Self::Tp(TpTarget::Spawn) => "spawn",
            Self::Tp(TpTarget::Home) => "home",
            Self::Tp(_) => "tp",
            Self::SetHome => "sethome",
            Self::Time(_) => "time",
            Self::Weather(_) => "weather",
            Self::Give { .. } => "give",
            Self::Clear => "clear",
            Self::SetBlock { .. } => "setblock",
            Self::Fly(_) => "fly",
            Self::Speed(_) => "speed",
            Self::Gravity(_) => "gravity",
            Self::TntSpeed(_) => "tntspeed",
            Self::Pos => "pos",
            Self::Seed => "seed",
            Self::Cheats(_) => "cheats",
            Self::Map => "map",
            Self::Minimap(_) => "minimap",
            Self::Waypoint(_) => "waypoint",
            Self::Dock(_) => "dock",
            Self::Me(_) => "me",
            Self::ClearChat => "clearchat",
            Self::Kill => "kill",
            Self::Heal(_) => "heal",
            Self::Spawnpoint => "spawnpoint",
            Self::Diet => "diet",
            Self::Dim(_) => "dim",
            Self::Ring(_) => "ring",
            Self::Vehicle(_) => "vehicle",
            Self::Edit(_) | Self::Boxlist { .. } => "edit",
            Self::Forceload(_) => "forceload",
        }
    }

    /// `/dock` 的参数：空为列出，数字为序号。
    pub(crate) fn dock(args: &[&str]) -> Option<Self> {
        match args {
            [] => Some(Self::Dock(None)),
            [n] => n.parse().ok().map(|n| Self::Dock(Some(n))),
            _ => None,
        }
    }

    /// `/gravity` 的参数：空为切换，`32` 是旧手感，`20` 是现行。
    pub(crate) fn gravity(args: &[&str]) -> Option<Self> {
        match args {
            [] => Some(Self::Gravity(None)),
            ["20"] => Some(Self::Gravity(Some(false))),
            ["32"] => Some(Self::Gravity(Some(true))),
            _ => None,
        }
    }

    /// 换成联机时发给服务端的指令；相对坐标传送、切换类以外的由别的通道处理时返回 `None`。
    #[must_use]
    pub fn cheat(&self) -> Option<Cheat> {
        Some(match *self {
            Self::Gamemode(m) => Cheat::Gamemode(m),
            Self::Tp(TpTarget::Spawn) => Cheat::Spawn,
            Self::Tp(TpTarget::Home) => Cheat::Home,
            Self::SetHome => Cheat::SetHome,
            Self::Fly(v) => Cheat::Fly(v),
            Self::Speed(k) => Cheat::Speed(k),
            Self::Gravity(v) => Cheat::Gravity(v),
            Self::TntSpeed(n) => Cheat::TntSpeed(n),
            Self::Clear => Cheat::Clear,
            Self::Heal(n) => Cheat::Heal(n),
            Self::Spawnpoint => Cheat::Spawnpoint,
            Self::Cheats(v) => Cheat::Cheats(v),
            Self::Seed => Cheat::Seed,
            Self::Diet => Cheat::Diet,
            Self::Ring(RingOp::Build) => Cheat::Ring(RingCmd::Build),
            Self::Ring(RingOp::Clear) => Cheat::Ring(RingCmd::Clear),
            Self::Vehicle(Some(ref kind)) => return Cheat::parse("vehicle", &[kind])?,
            _ => return None,
        })
    }

    /// 是否需要作弊权限（创造模式或 `/cheats on`）。以 [`crate::SPECS`] 的标记为准。
    pub fn is_privileged(&self) -> bool {
        crate::spec::find(self.name()).is_some_and(|s| s.privileged)
    }
}
