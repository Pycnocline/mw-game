//! 地图册、遗物罗盘与地貌沙盘。

use mw_coord::{coord, Coord};
use std::collections::BTreeSet;

/// 地图册里的一页：以 `center` 为中心、半边长 `half` 的方形范围。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MapPage {
    /// 中心 `(x, z)`。
    pub center: (Coord, Coord),
    /// 半边长。
    pub half: i32,
}

impl MapPage {
    fn contains(&self, x: Coord, z: Coord) -> bool {
        (x - self.center.0).abs() <= coord(self.half)
            && (z - self.center.1).abs() <= coord(self.half)
    }
}

/// 地图册：收纳多张地图，打开自动翻到所在位置，可手动缩放与居中。
#[derive(Clone, Debug)]
pub struct Atlas {
    /// 收纳的地图页。
    pub pages: Vec<MapPage>,
    /// 当前页下标。
    pub page: usize,
    /// 缩放档，夹在 `[0, max_zoom]`。
    pub zoom: u8,
    max_zoom: u8,
}

impl Atlas {
    /// 新建地图册；`max_zoom` 为最大缩放档（说明列没有数值，由调用方给）。
    pub fn new(pages: Vec<MapPage>, max_zoom: u8) -> Self {
        Self {
            pages,
            page: 0,
            zoom: 0,
            max_zoom,
        }
    }

    /// 打开：翻到包含玩家位置的页，多页包含时取中心离玩家最近的（平局取靠前的）；
    /// 没有页包含则停在原页。返回当前页下标。
    pub fn open_at(&mut self, x: Coord, z: Coord) -> usize {
        let d = |p: &MapPage| mw_coord::gap_sq(p.center.0, x) + mw_coord::gap_sq(p.center.1, z);
        let best = (0..self.pages.len())
            .filter(|&i| self.pages[i].contains(x, z))
            .min_by_key(|&i| (d(&self.pages[i]), i));
        self.page = best.unwrap_or(self.page);
        self.page
    }

    /// 手动缩放，夹在允许范围内。
    pub fn set_zoom(&mut self, zoom: u8) {
        self.zoom = zoom.min(self.max_zoom);
    }

    /// 居中：返回当前页应居中的坐标；没有页返回 `None`。
    pub fn recenter(&self) -> Option<(Coord, Coord)> {
        self.pages.get(self.page).map(|p| p.center)
    }

    /// 联机时可共享给队伍；单人时不能。
    pub fn can_share(multiplayer: bool) -> bool {
        multiplayer
    }
}

/// 罗盘指向的目标。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompassTarget {
    /// 最近一次遗物箱。
    Relic((Coord, Coord)),
    /// 家标记。
    Home((Coord, Coord)),
}

/// 罗盘读数：目标种类与八向方位，故意不含距离。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CompassReading {
    /// 指向的目标。
    pub target: CompassTarget,
    /// 八向：0 北、1 东北、2 东、3 东南、4 南、5 西南、6 西、7 西北（北为 z 减小）；已在目标上为 `None`。
    pub octant: Option<u8>,
}

/// 遗物罗盘读数。`relics` 为（死亡时刻，遗物箱坐标），取时刻最大的；
/// 没有遗物箱时指向家标记，都没有返回 `None`。
pub fn death_compass(
    from: (Coord, Coord),
    relics: &[(u64, (Coord, Coord))],
    home: Option<(Coord, Coord)>,
) -> Option<CompassReading> {
    let target = match relics.iter().max_by_key(|(t, _)| *t) {
        Some((_, p)) => CompassTarget::Relic(*p),
        None => CompassTarget::Home(home?),
    };
    let (CompassTarget::Relic(p) | CompassTarget::Home(p)) = target;
    Some(CompassReading {
        target,
        octant: octant(i64::from(p.0 - from.0), i64::from(p.1 - from.1)),
    })
}

/// 八向方位：偏角用 tan22.5° 的整数近似 5/12 分界。
fn octant(dx: i64, dz: i64) -> Option<u8> {
    if dx == 0 && dz == 0 {
        return None;
    }
    let (ax, az) = (dx.saturating_abs(), dz.saturating_abs());
    let (north, east) = (dz < 0, dx > 0);
    Some(if az.saturating_mul(5) >= ax.saturating_mul(12) {
        if north {
            0
        } else {
            4
        }
    } else if ax.saturating_mul(5) >= az.saturating_mul(12) {
        if east {
            2
        } else {
            6
        }
    } else {
        match (north, east) {
            (true, true) => 1,
            (false, true) => 3,
            (false, false) => 5,
            (true, false) => 7,
        }
    })
}

/// 地貌沙盘：在 `area = (x0, z0, x1, z1)` 内每隔 `step` 格采样一点，
/// 只返回已探索的点 `(x, z, 高度)`；`step` 越大缩得越小，0 按 1 处理。
pub fn relief_samples(
    explored: &BTreeSet<(Coord, Coord)>,
    height: impl Fn(Coord, Coord) -> Coord,
    area: (Coord, Coord, Coord, Coord),
    step: i32,
) -> Vec<(Coord, Coord, Coord)> {
    let (x0, z0, x1, z1) = area;
    let s = step.max(1) as usize;
    let mut out = Vec::new();
    for z in (z0..=z1).step_by(s) {
        for x in (x0..=x1).step_by(s) {
            if explored.contains(&(x, z)) {
                out.push((x, z, height(x, z)));
            }
        }
    }
    out
}
