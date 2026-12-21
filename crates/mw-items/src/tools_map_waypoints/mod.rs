//! 地图与路标规则：路标簿、路牌、指南针方位、六个地图图层、小地图与寻路项链。
//! 路标簿、路牌、方位与指南针在本文件，图层、小地图与区块缓存在 `layers`。
//! 只处理整数坐标与集合，不碰渲染；同样输入得到同样结果。

mod layers;

pub use layers::*;

/// 整数格坐标。
pub type Pos = (i32, i32, i32);

/// 八向方位，自北起顺时针（北为 -z，东为 +x）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bearing {
    /// 北。
    N,
    /// 东北。
    NE,
    /// 东。
    E,
    /// 东南。
    SE,
    /// 南。
    S,
    /// 西南。
    SW,
    /// 西。
    W,
    /// 西北。
    NW,
}

/// 从 `from` 看向 `to` 的八向方位，只看水平面；两点重合时为 `None`。
/// 按 5/12 近似 tan 22.5° 划分扇区，纯整数。
pub fn bearing(from: Pos, to: Pos) -> Option<Bearing> {
    let (dx, dz) = (i64::from(to.0 - from.0), i64::from(to.2 - from.2));
    if dx == 0 && dz == 0 {
        return None;
    }
    let (ax, az) = (dx.abs(), dz.abs());
    let diag = 12 * ax.min(az) >= 5 * ax.max(az);
    Some(match (dx.signum(), dz.signum(), diag) {
        (_, -1, false) if ax < az => Bearing::N,
        (_, 1, false) if ax < az => Bearing::S,
        (1, _, false) => Bearing::E,
        (-1, _, false) => Bearing::W,
        (1, -1, true) => Bearing::NE,
        (1, 1, true) => Bearing::SE,
        (-1, 1, true) => Bearing::SW,
        _ => Bearing::NW,
    })
}

/// 一个手动路标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waypoint {
    /// 路标编号，在路标簿内唯一。
    pub id: u32,
    /// 名称。
    pub name: String,
    /// 位置。
    pub pos: Pos,
    /// 世界里是否显示光柱（可关闭）。
    pub beam: bool,
    /// 是否队伍可见。
    pub team: bool,
}

/// 路标簿，按编号升序保存。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct WaypointBook {
    list: Vec<Waypoint>,
    next: u32,
}

impl WaypointBook {
    /// 新增路标（光柱默认开，仅自己可见），返回编号。
    pub fn add(&mut self, name: &str, pos: Pos) -> u32 {
        self.next += 1;
        let id = self.next;
        let name = name.to_owned();
        self.list.push(Waypoint {
            id,
            name,
            pos,
            beam: true,
            team: false,
        });
        id
    }

    /// 删除路标。
    pub fn remove(&mut self, id: u32) -> bool {
        let n = self.list.len();
        self.list.retain(|w| w.id != id);
        self.list.len() != n
    }

    /// 按编号查找。
    pub fn get(&self, id: u32) -> Option<&Waypoint> {
        self.list.iter().find(|w| w.id == id)
    }

    /// 开关光柱显示。
    pub fn set_beam(&mut self, id: u32, on: bool) {
        if let Some(w) = self.list.iter_mut().find(|w| w.id == id) {
            w.beam = on;
        }
    }

    /// 设为队伍可见或仅自己可见。
    pub fn set_team(&mut self, id: u32, on: bool) {
        if let Some(w) = self.list.iter_mut().find(|w| w.id == id) {
            w.team = on;
        }
    }

    /// 下一个路标编号减一，即已发出的最大编号；存档恢复用。
    pub fn last_id(&self) -> u32 {
        self.next
    }

    /// 从存档恢复：编号须严格升序且不超过 `last_id`，否则返回 `None`。
    pub fn restore(list: Vec<Waypoint>, last_id: u32) -> Option<Self> {
        let ordered = list.windows(2).all(|w| w[0].id < w[1].id);
        let bounded = list.iter().all(|w| w.id >= 1 && w.id <= last_id);
        (ordered && bounded).then_some(WaypointBook {
            list,
            next: last_id,
        })
    }

    /// 全部路标。
    pub fn all(&self) -> &[Waypoint] {
        &self.list
    }

    /// 队友能看到的路标。
    pub fn team_visible(&self) -> Vec<&Waypoint> {
        self.list.iter().filter(|w| w.team).collect()
    }

    /// 世界里要画光柱的路标。
    pub fn beams(&self) -> Vec<&Waypoint> {
        self.list.iter().filter(|w| w.beam).collect()
    }

    /// 离 `from` 最近的路标（水平距离平方，相同取编号小者）；寻路项链用它。
    pub fn nearest(&self, from: Pos) -> Option<&Waypoint> {
        self.list.iter().min_by_key(|w| (d2(from, w.pos), w.id))
    }
}

fn d2(a: Pos, b: Pos) -> i64 {
    let (dx, dz) = (i64::from(a.0 - b.0), i64::from(a.2 - b.2));
    dx * dx + dz * dz
}

/// 路牌箭头：固定方向，或指向某个路标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arrow {
    /// 固定的八向方位。
    Fixed(Bearing),
    /// 指向路标簿里的某个路标。
    Waypoint(u32),
}

/// 路牌：三行文字加一个箭头，队伍可见。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Signpost {
    /// 三行文字。
    pub lines: [String; 3],
    /// 箭头。
    pub arrow: Arrow,
}

impl Signpost {
    /// 在 `at` 处看到的箭头方位；指向的路标不存在或就在脚下时为 `None`。
    pub fn shown_arrow(&self, at: Pos, book: &WaypointBook) -> Option<Bearing> {
        match self.arrow {
            Arrow::Fixed(b) => Some(b),
            Arrow::Waypoint(id) => bearing(at, book.get(id)?.pos),
        }
    }
}

/// 指南针目标：选定了路标就指向它，否则指向出生点。
pub fn compass_target(spawn: Pos, book: &WaypointBook, selected: Option<u32>) -> Pos {
    selected
        .and_then(|id| book.get(id))
        .map_or(spawn, |w| w.pos)
}

/// 寻路项链：给出屏幕边缘要显示的最近路标方向，没有路标或就在脚下时为 `None`。
pub fn necklace_direction(book: &WaypointBook, from: Pos) -> Option<Bearing> {
    bearing(from, book.nearest(from)?.pos)
}
