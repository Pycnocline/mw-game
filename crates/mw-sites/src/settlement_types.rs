//! 场地-图聚落规划器的数据结构与候选地块切分辅助。

pub use crate::ir::{MarkerKind, PlotMeta, PlotZone, Rot4, Tag, VillageBlueprintMeta};
use crate::metrics::Dir4;
use crate::sieve::PlannedSite;
use mw_worldgen::hash::{below, hash3_versioned};
use mw_worldgen::terrain::HeightSource;

/// 聚落规划散列盐值。
pub(crate) const SETTLE_SALT: u32 = 0x5345_544C;
/// 聚落最大水平布局半径（格，严格小于 `Tier::Village` 的 `max_radius = 64`）。
pub const SETTLEMENT_MAX_RADIUS: i64 = 32;

/// 聚落中心公共锚点原型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettlementAnchorKind {
    /// 广场水井。
    WellSquare = 0,
    /// 青铜钟亭。
    BellPavilion = 1,
    /// 绿洲水池。
    OasisPool = 2,
    /// 浅岸码头。
    Dock = 3,
    /// 冻原聚炉。
    TundraHearth = 4,
}

/// 聚落主干道路段类型。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SettlementRoadKind {
    /// 顺坡碎石步道。
    Path,
    /// 陡坡踏步石阶（`|Δh| > 1`）。
    Stepped,
    /// 浅水木质栈道。
    Boardwalk,
}

/// 聚落道路单格规划记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettlementRoadTile {
    /// 世界坐标 `[x, y, z]`。
    pub pos: [i64; 3],
    /// 路段类型。
    pub kind: SettlementRoadKind,
}

/// 纯整数 2D AABB 水平矩形（含边界，与 `Rot4` 轴对齐地块等价）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlotRect {
    /// 最小 X（含）。
    pub min_x: i64,
    /// 最小 Z（含）。
    pub min_z: i64,
    /// 最大 X（含）。
    pub max_x: i64,
    /// 最大 Z（含）。
    pub max_z: i64,
}

impl PlotRect {
    /// 判断两矩形是否相交（含边界）。
    pub const fn overlaps(&self, other: &Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_z <= other.max_z
            && self.max_z >= other.min_z
    }

    /// 判断水平点是否落在矩形内（含边界）。
    pub const fn contains(&self, x: i64, z: i64) -> bool {
        x >= self.min_x && x <= self.max_x && z >= self.min_z && z <= self.max_z
    }
}

/// 剖分后的单个聚落地块。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plot {
    /// 最小角世界坐标 `[x, frontage_y, z]`。
    pub origin: [i64; 3],
    /// 主朝向（90° 整数旋转）。
    pub rot: Rot4,
    /// 沿 X 轴宽度（格）。
    pub width: i64,
    /// 沿 Z 轴进深（格）。
    pub depth: i64,
    /// 地块临路基准高度。
    pub frontage_y: i64,
    /// 功能分区。
    pub zone: PlotZone,
    /// 住宅床位世界坐标。
    pub bed_pos: Option<[i64; 3]>,
    /// 工坊工位世界坐标。
    pub workstation_pos: Option<[i64; 3]>,
    /// 村民入住落脚点世界坐标。
    pub spawn_pos: [i64; 3],
    /// 语义标签。
    pub tag: Option<Tag>,
}

impl Plot {
    /// 返回地块水平 2D AABB（含边界）。
    pub const fn rect(&self) -> PlotRect {
        PlotRect {
            min_x: self.origin[0],
            min_z: self.origin[2],
            max_x: self.origin[0] + self.width - 1,
            max_z: self.origin[2] + self.depth - 1,
        }
    }

    /// 转换为只读 [`PlotMeta`] 契约条目。
    pub const fn to_meta(&self) -> PlotMeta {
        PlotMeta {
            origin: self.origin,
            rot: self.rot,
            width: self.width,
            depth: self.depth,
            zone: self.zone,
            bed_pos: self.bed_pos,
            workstation_pos: self.workstation_pos,
            spawn_pos: self.spawn_pos,
            tag: self.tag,
        }
    }
}

/// 单个聚落的完整场地-图规划结果。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettlementPlan {
    /// 只读空间契约（供单机与独立服务端绑定 `mw-village`）。
    pub meta: VillageBlueprintMeta,
    /// 中心公共锚点原型。
    pub anchor_kind: SettlementAnchorKind,
    /// 由主坡度或水岸决定的基准朝向。
    pub base_rot: Rot4,
    /// 中心公共广场范围。
    pub plaza: PlotRect,
    /// 顺坡主干道路格列表。
    pub roads: Vec<SettlementRoadTile>,
    /// 全部已剖分且互不重叠、不覆盖主干道的地块（含 `Anchor`）。
    pub plots: Vec<Plot>,
}

pub(crate) fn pick_base_rot(seed: i64, site: &PlannedSite, height: &dyn HeightSource) -> Rot4 {
    if let Some(dir) = site.metrics.shoreline_dir {
        return match dir {
            Dir4::North => Rot4::R0,
            Dir4::East => Rot4::R90,
            Dir4::South => Rot4::R180,
            Dir4::West => Rot4::R270,
        };
    }
    let [ax, _, az] = site.anchor;
    let gx = height.surface(seed, ax + 8, az) - height.surface(seed, ax - 8, az);
    let gz = height.surface(seed, ax, az + 8) - height.surface(seed, ax, az - 8);
    if gx.abs() >= gz.abs() {
        if gx > 0 {
            Rot4::R270
        } else {
            Rot4::R90
        }
    } else if gz > 0 {
        Rot4::R0
    } else {
        Rot4::R180
    }
}

pub(crate) fn pick_anchor_kind(site: &PlannedSite) -> SettlementAnchorKind {
    match crate::villages::VillageArchetype::from_u16(site.archetype) {
        Some(crate::villages::VillageArchetype::TerracedHamlet)
        | Some(crate::villages::VillageArchetype::CliffGallery) => {
            SettlementAnchorKind::BellPavilion
        }
        Some(crate::villages::VillageArchetype::RiverBoardwalk) => SettlementAnchorKind::Dock,
        Some(crate::villages::VillageArchetype::OasisRingwell) => SettlementAnchorKind::OasisPool,
        Some(crate::villages::VillageArchetype::TundraHearthcamp) => {
            SettlementAnchorKind::TundraHearth
        }
        None => SettlementAnchorKind::WellSquare,
    }
}

pub(crate) fn dir_vec(rot: Rot4) -> (i64, i64) {
    match rot {
        Rot4::R0 => (0, -1),
        Rot4::R90 => (1, 0),
        Rot4::R180 => (0, 1),
        Rot4::R270 => (-1, 0),
    }
}

pub(crate) fn rotate_idx(base: Rot4, offset: usize) -> Rot4 {
    let idx = match base {
        Rot4::R0 => 0,
        Rot4::R90 => 1,
        Rot4::R180 => 2,
        Rot4::R270 => 3,
    };
    match (idx + offset) % 4 {
        0 => Rot4::R0,
        1 => Rot4::R90,
        2 => Rot4::R180,
        _ => Rot4::R270,
    }
}

pub(crate) fn build_zone_queue(
    seed: i64,
    site: &PlannedSite,
) -> Vec<(PlotZone, i64, i64, Option<Tag>)> {
    let h = hash3_versioned(1, seed, SETTLE_SALT, site.cell[0], 0, site.cell[1]);
    let home_count = 4 + below(h, 2) as usize;
    let mut q = vec![
        (PlotZone::Farmer, 7, 7, Some(Tag::FarmPlot)),
        (PlotZone::Mason, 6, 6, Some(Tag::Workshop)),
        (PlotZone::Smith, 6, 6, Some(Tag::Workshop)),
        (PlotZone::Peddler, 6, 5, Some(Tag::Workshop)),
        (PlotZone::CargoYard, 7, 7, Some(Tag::CargoYard)),
    ];
    for _ in 0..home_count {
        q.push((PlotZone::Home, 6, 6, Some(Tag::Home)));
    }
    q
}

fn span_axis(base: i64, step: i64, side: i64, len: i64) -> (i64, i64) {
    let start = if step != 0 {
        base.min(base + step * (len - 1))
    } else if side > 0 {
        base
    } else {
        base - len + 1
    };
    (start, start + len - 1)
}

pub(crate) fn candidate_slots(
    anchor: [i64; 3],
    base_rot: Rot4,
    branches: &[Rot4],
    branch_len: i64,
    w: i64,
    d: i64,
) -> Vec<(PlotRect, Rot4)> {
    let (mut slots, ax, az) = (Vec::new(), anchor[0], anchor[2]);
    for &br in branches {
        let (dx, dz) = dir_vec(br);
        let (px, pz) = (-dz, dx);
        for &dist in &[5i64, 13, 21] {
            if dist + w.max(d) > branch_len + 8 {
                continue;
            }
            for side in [-1i64, 1] {
                let (cx, cz) = (
                    ax + dx * dist + px * side * 3,
                    az + dz * dist + pz * side * 3,
                );
                let (min_x, max_x) = span_axis(cx, dx, side, w);
                let (min_z, max_z) = span_axis(cz, dz, side, d);
                let rot = rotate_idx(br, if side > 0 { 1 } else { 3 });
                let r = PlotRect {
                    min_x,
                    min_z,
                    max_x,
                    max_z,
                };
                slots.push((r, rot));
            }
        }
    }
    for off in [
        (-28, -28),
        (21, -28),
        (-28, 21),
        (21, 21),
        (-19, -28),
        (12, -28),
        (-19, 21),
        (12, 21),
        (-28, -19),
        (21, -19),
        (-28, 12),
        (21, 12),
    ] {
        slots.push((
            PlotRect {
                min_x: ax + off.0,
                min_z: az + off.1,
                max_x: ax + off.0 + w - 1,
                max_z: az + off.1 + d - 1,
            },
            base_rot,
        ));
    }
    slots
}
