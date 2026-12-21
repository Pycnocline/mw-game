//! 路标管理：排序、启停、改色改图标、死亡点自动生成与清除。

/// 方块坐标 `(x, y, z)`。
pub type Pos = (i32, i32, i32);

/// 路标可选的 8 种颜色。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WpColor {
    /// 红。
    Red,
    /// 橙。
    Orange,
    /// 黄。
    Yellow,
    /// 绿。
    Green,
    /// 青。
    Cyan,
    /// 蓝。
    Blue,
    /// 紫。
    Purple,
    /// 白。
    White,
}

impl WpColor {
    /// 8 种颜色，按编号顺序。
    pub const ALL: [WpColor; 8] = [
        Self::Red,
        Self::Orange,
        Self::Yellow,
        Self::Green,
        Self::Cyan,
        Self::Blue,
        Self::Purple,
        Self::White,
    ];

    /// 颜色编号 0..=7。
    pub fn index(self) -> u8 {
        Self::ALL.iter().position(|c| *c == self).unwrap_or(0) as u8
    }

    /// 由编号取颜色；超出 7 返回 `None`。
    pub fn from_index(i: u8) -> Option<Self> {
        Self::ALL.get(usize::from(i)).copied()
    }
}

/// 一个路标。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Waypoint {
    /// 编号，管理器内唯一。
    pub id: u32,
    /// 名称。
    pub name: String,
    /// 坐标。
    pub pos: Pos,
    /// 所在维度。
    pub dim: String,
    /// 是否启用（停用的不在地图与屏幕上显示）。
    pub enabled: bool,
    /// 颜色。
    pub color: WpColor,
    /// 图标编号。
    pub icon: u16,
    /// 是否为死亡点。
    pub death: bool,
    /// 是否为临时光柱（分享后选择“临时”，不进存档）。
    pub temporary: bool,
}

/// 路标列表的排序依据。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortBy {
    /// 按到 `from` 的距离，近的在前。
    Distance(Pos),
    /// 按名称字典序。
    Name,
    /// 按维度名，同维度再按名称。
    Dimension,
}

/// 路标管理器。
#[derive(Clone, Debug, Default)]
pub struct WaypointManager {
    list: Vec<Waypoint>,
    next_id: u32,
}

fn dist2(a: Pos, b: Pos) -> i64 {
    let d = |p: i32, q: i32| i64::from(p) - i64::from(q);
    d(a.0, b.0).pow(2) + d(a.1, b.1).pow(2) + d(a.2, b.2).pow(2)
}

impl WaypointManager {
    /// 新增路标（启用，白色，图标 0），返回编号。
    pub fn add(&mut self, name: &str, pos: Pos, dim: &str) -> u32 {
        self.push(name, pos, dim, false, false)
    }

    pub(crate) fn push(&mut self, name: &str, pos: Pos, dim: &str, death: bool, temp: bool) -> u32 {
        let id = self.next_id;
        self.next_id += 1;
        self.list.push(Waypoint {
            id,
            name: name.to_owned(),
            pos,
            dim: dim.to_owned(),
            enabled: true,
            color: WpColor::White,
            icon: 0,
            death,
            temporary: temp,
        });
        id
    }

    /// 全部路标，按添加顺序。
    pub fn all(&self) -> &[Waypoint] {
        &self.list
    }

    fn edit(&mut self, id: u32, f: impl FnOnce(&mut Waypoint)) -> bool {
        self.list.iter_mut().find(|w| w.id == id).map(f).is_some()
    }

    /// 启用或停用；找不到编号返回假。
    pub fn set_enabled(&mut self, id: u32, on: bool) -> bool {
        self.edit(id, |w| w.enabled = on)
    }

    /// 改色；找不到编号返回假。
    pub fn set_color(&mut self, id: u32, color: WpColor) -> bool {
        self.edit(id, |w| w.color = color)
    }

    /// 改图标；找不到编号返回假。
    pub fn set_icon(&mut self, id: u32, icon: u16) -> bool {
        self.edit(id, |w| w.icon = icon)
    }

    /// 玩家死亡：在死亡位置自动生成一个死亡点路标，返回编号。
    pub fn record_death(&mut self, pos: Pos, dim: &str) -> u32 {
        self.push("death", pos, dim, true, false)
    }

    /// 清除全部死亡点，返回清除的个数。
    pub fn clear_deaths(&mut self) -> usize {
        let n = self.list.len();
        self.list.retain(|w| !w.death);
        n - self.list.len()
    }

    /// 排序后的路标（编号为最后的平局依据，结果稳定）。
    pub fn sorted(&self, by: SortBy) -> Vec<&Waypoint> {
        let mut v: Vec<&Waypoint> = self.list.iter().collect();
        match by {
            SortBy::Distance(from) => v.sort_by_key(|w| (dist2(from, w.pos), w.id)),
            SortBy::Name => v.sort_by(|a, b| (&a.name, a.id).cmp(&(&b.name, b.id))),
            SortBy::Dimension => {
                v.sort_by(|a, b| (&a.dim, &a.name, a.id).cmp(&(&b.dim, &b.name, b.id)))
            }
        }
        v
    }
}
