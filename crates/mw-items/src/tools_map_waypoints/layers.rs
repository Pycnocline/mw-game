//! 地图图层、死亡点、区块缓存与小地图。

use mw_coord::{coord, Coord};
use std::collections::{BTreeMap, BTreeSet};

use super::{Bearing, Pos, WaypointBook};

/// 死亡点最多保留的次数。
pub const DEATH_KEEP: usize = 3;

/// 死亡点记录，只留最近 [`DEATH_KEEP`] 次，最新的在前。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeathLog(Vec<Pos>);

impl DeathLog {
    /// 记一次死亡。
    pub fn record(&mut self, pos: Pos) {
        self.0.insert(0, pos);
        self.0.truncate(DEATH_KEEP);
    }

    /// 当前记录，最新的在前。
    pub fn points(&self) -> &[Pos] {
        &self.0
    }
}

/// 矿脉层：只显示已探测到的矿床。`deposits` 为（位置，是否已探测）。
pub fn layer_ore(deposits: &[(Pos, bool)]) -> Vec<Pos> {
    deposits.iter().filter(|d| d.1).map(|d| d.0).collect()
}

/// 设备层：返回（位置，是否标红），异常设备标红。`devices` 为（位置，是否异常）。
pub fn layer_device(devices: &[(Pos, bool)]) -> Vec<(Pos, bool)> {
    devices.to_vec()
}

/// 洞穴层：按高度切片，只显示已走过的洞道格。
pub fn layer_cave(walked: &BTreeSet<Pos>, y: i32) -> Vec<Pos> {
    walked.iter().copied().filter(|p| p.1 == coord(y)).collect()
}

/// 一名队友。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Mate {
    /// 位置。
    pub pos: Pos,
    /// 朝向。
    pub facing: Bearing,
    /// 是否在线。
    pub online: bool,
}

/// 队友层：只显示在线队友的位置与朝向，离线不显示。
pub fn layer_team(mates: &[Mate]) -> Vec<(Pos, Bearing)> {
    mates
        .iter()
        .filter(|m| m.online)
        .map(|m| (m.pos, m.facing))
        .collect()
}

/// 地图的区块缓存：每个区块存一份颜色与高度。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkCache {
    edge: i32,
    cells: BTreeMap<(Coord, Coord), (u32, i32)>,
}

impl ChunkCache {
    /// 区块边长（格）由调用方给出，必须为正。
    pub fn new(edge: i32) -> Self {
        Self {
            edge: edge.max(1),
            cells: BTreeMap::new(),
        }
    }

    /// 坐标所属的区块。
    pub fn chunk_of(&self, pos: Pos) -> (Coord, Coord) {
        (
            pos.0.div_euclid(coord(self.edge)),
            pos.2.div_euclid(coord(self.edge)),
        )
    }

    /// 写入区块的颜色（0xRRGGBB）与高度。
    pub fn store(&mut self, chunk: (Coord, Coord), color: u32, height: i32) {
        self.cells.insert(chunk, (color, height));
    }

    /// 读取区块缓存。
    pub fn get(&self, chunk: (Coord, Coord)) -> Option<(u32, i32)> {
        self.cells.get(&chunk).copied()
    }
}

/// 小地图的显示状态。缩放档位范围由调用方给出。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Minimap {
    /// 是否显示。
    pub on: bool,
    /// 当前缩放档。
    pub zoom: u8,
    min: u8,
    max: u8,
}

impl Minimap {
    /// 新建，默认开启，缩放在最小档。
    pub fn new(min: u8, max: u8) -> Self {
        Self {
            on: true,
            zoom: min,
            min,
            max: max.max(min),
        }
    }

    /// 放大一档，到顶不动。
    pub fn zoom_in(&mut self) {
        self.zoom = (self.zoom + 1).min(self.max);
    }

    /// 缩小一档，到底不动。
    pub fn zoom_out(&mut self) {
        self.zoom = self.zoom.saturating_sub(1).max(self.min);
    }

    /// 取出画面里要显示的内容：已探索的地表格（以 `center` 为中心、半宽 `half`）、
    /// 路标与死亡点。生物与他人不在输入里，也就不会出现。关闭时什么都不画。
    pub fn view(
        &self,
        explored: &BTreeSet<(Coord, Coord)>,
        center: Pos,
        half: i32,
        book: &WaypointBook,
        deaths: &DeathLog,
    ) -> MinimapView {
        if !self.on {
            return MinimapView::default();
        }
        let near = |x: Coord, z: Coord| {
            (x - center.0).abs() <= coord(half) && (z - center.2).abs() <= coord(half)
        };
        MinimapView {
            cells: explored
                .iter()
                .copied()
                .filter(|&(x, z)| near(x, z))
                .collect(),
            waypoints: book
                .all()
                .iter()
                .filter(|w| near(w.pos.0, w.pos.2))
                .map(|w| w.id)
                .collect(),
            deaths: deaths
                .points()
                .iter()
                .copied()
                .filter(|p| near(p.0, p.2))
                .collect(),
        }
    }
}

/// 小地图一帧的内容。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MinimapView {
    /// 已探索的地表格 (x, z)。
    pub cells: Vec<(Coord, Coord)>,
    /// 范围内的路标编号。
    pub waypoints: Vec<u32>,
    /// 范围内的死亡点。
    pub deaths: Vec<Pos>,
}
