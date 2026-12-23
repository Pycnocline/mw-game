//! 纯坐标、零区块加载的远景结构轮廓查询接口。
//!
//! 供远景地标与地平线剪影系统使用，不触发任何区块生成。

use crate::plan::{ExclusionSet, Tier};
use crate::sieve::{sites_in_padded_rect, PlanCtx, PlannedSite};
use crate::towers::{TowerArchetype, TowerParams};
use crate::villages::VillageArchetype;
use mw_worldgen::climate::ClimateSource;
use mw_worldgen::terrain::HeightSource;

/// 远景粗粒度长方体代理（世界坐标，含边界）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoarseBox {
    /// 最小角 `[x, y, z]`。
    pub min: [i64; 3],
    /// 最大角 `[x, y, z]`。
    pub max: [i64; 3],
    /// 材质语义索引（用于远景着色区分）。
    pub shade: u8,
}

/// 供远景与罗盘查询的轻量结构摘要（不加载任何区块）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SiteSummary {
    /// 稳定 64 位站点标识。
    pub id: u64,
    /// 层级序号（0 = 奇观，1 = 村庄，2 = 高塔，3 = 地牢，4 = 小屋）。
    pub tier: u8,
    /// 原型编号。
    pub archetype: u16,
    /// 站点锚点世界坐标。
    pub anchor: [i64; 3],
    /// 站点实际三维包围盒 `[min, max]`（含边界）。
    pub bounds: [[i64; 3]; 2],
    /// 粗粒度长方体剪影代理（均落在 `bounds` 内）。
    pub silhouette: Vec<CoarseBox>,
}

fn village_silhouette(
    site: &PlannedSite,
    clamp_box: impl Fn([i64; 3], [i64; 3], u8) -> CoarseBox,
) -> Vec<CoarseBox> {
    let [ax, ay, az] = site.anchor;
    match VillageArchetype::from_u16(site.archetype) {
        Some(VillageArchetype::TerracedHamlet) => vec![
            clamp_box([ax - 4, ay - 2, az - 4], [ax + 4, ay, az + 4], 0),
            clamp_box([ax - 2, ay + 1, az - 2], [ax + 2, ay + 4, az + 2], 1),
            clamp_box([ax - 2, ay + 5, az - 2], [ax + 2, ay + 6, az + 2], 2),
        ],
        Some(VillageArchetype::RiverBoardwalk) => vec![
            clamp_box([ax - 6, ay - 1, az + 2], [ax + 6, ay + 3, az + 4], 1),
            clamp_box([ax - 3, ay + 1, az - 3], [ax, ay + 8, az], 2),
            clamp_box([ax - 3, ay + 9, az - 3], [ax, ay + 9, az], 3),
        ],
        Some(VillageArchetype::OasisRingwell) => vec![
            clamp_box([ax - 4, ay - 1, az - 4], [ax + 4, ay, az + 4], 0),
            clamp_box([ax - 5, ay + 1, az - 5], [ax - 3, ay + 7, az - 3], 2),
            clamp_box([ax - 5, ay + 8, az - 5], [ax - 3, ay + 8, az - 3], 5),
        ],
        Some(VillageArchetype::TundraHearthcamp) => vec![
            clamp_box([ax - 4, ay - 1, az - 4], [ax + 4, ay, az + 4], 0),
            clamp_box([ax + 1, ay + 1, az - 3], [ax + 3, ay + 4, az - 1], 1),
            clamp_box([ax - 2, ay + 1, az - 2], [ax + 2, ay + 2, az + 2], 3),
        ],
        Some(VillageArchetype::CliffGallery) => vec![
            clamp_box([ax - 9, ay - 2, az - 6], [ax + 9, ay + 15, az - 4], 0),
            clamp_box([ax - 8, ay + 5, az - 3], [ax + 8, ay + 6, az - 1], 1),
            clamp_box([ax - 2, ay + 1, az - 2], [ax + 2, ay + 5, az + 2], 2),
        ],
        None => vec![
            clamp_box([ax - 4, ay - 1, az - 4], [ax + 4, ay, az + 4], 0),
            clamp_box([ax - 3, ay + 1, az - 3], [ax + 3, ay + 4, az + 3], 1),
            clamp_box([ax - 3, ay + 5, az - 3], [ax + 3, ay + 5, az + 3], 2),
        ],
    }
}

fn tower_silhouette(
    site: &PlannedSite,
    clamp_box: impl Fn([i64; 3], [i64; 3], u8) -> CoarseBox,
) -> Vec<CoarseBox> {
    let [ax, ay, az] = site.anchor;
    let max_y = site.bounds[1][1];
    let arch = TowerArchetype::from_u16(site.archetype);
    let Some(arch) = arch else {
        return vec![
            clamp_box([ax - 3, ay - 1, az - 3], [ax + 3, ay, az + 3], 0),
            clamp_box([ax - 2, ay + 1, az - 2], [ax + 2, ay + 10, az + 2], 1),
            clamp_box([ax - 3, ay + 11, az - 3], [ax + 3, ay + 11, az + 3], 2),
        ];
    };
    let p = TowerParams::from_site_id(site.id, arch);
    let h = i64::from(p.main_h).min(max_y - ay - 1).max(16);
    match arch {
        TowerArchetype::CantileverBeacon => vec![
            clamp_box([ax - 4, ay - 2, az - 4], [ax + 4, ay, az + 4], 0),
            clamp_box([ax - 3, ay + 1, az - 3], [ax + 3, ay + h / 3, az + 3], 1),
            clamp_box(
                [ax - 4, ay + h / 3 + 1, az - 4],
                [ax + 4, ay + h - 2, az + 4],
                2,
            ),
            clamp_box(
                [ax - 6, ay + h / 2, az - 2],
                [ax + 6, ay + h / 2 + 2, az + 2],
                2,
            ),
            clamp_box(
                [ax - 4, ay + h - 1, az - 4],
                [ax + 4, ay + h + 1, az + 4],
                3,
            ),
        ],
        TowerArchetype::SpiralObservatory => vec![
            clamp_box([ax - 6, ay - 2, az - 6], [ax + 6, ay, az + 6], 0),
            clamp_box(
                [ax - 5, ay + 1, az - 5],
                [ax + 5, ay + (h * 5) / 8, az + 5],
                1,
            ),
            clamp_box(
                [ax - 4, ay + (h * 5) / 8 + 1, az - 4],
                [ax + 4, ay + h - 5, az + 4],
                1,
            ),
            clamp_box(
                [ax - 4, ay + h - 4, az - 4],
                [ax + 4, ay + h - 2, az + 4],
                4,
            ),
            clamp_box(
                [ax - 2, ay + h - 1, az - 2],
                [ax + 2, ay + h + 1, az + 2],
                4,
            ),
        ],
        TowerArchetype::CanyonViaduct => {
            let hs = i64::from(p.half_span);
            let deck_y = ay + h / 2;
            let bx = |u0: i64, y0: i64, v0: i64, u1: i64, y1: i64, v1: i64, sh: u8| {
                if p.along_z {
                    clamp_box([ax + v0, y0, az + u0], [ax + v1, y1, az + u1], sh)
                } else {
                    clamp_box([ax + u0, y0, az + v0], [ax + u1, y1, az + v1], sh)
                }
            };
            vec![
                bx(-hs - 3, ay - 4, -3, -hs + 3, ay + h - 1, 3, 0),
                bx(hs - 3, ay - 4, -3, hs + 3, ay + h - 1, 3, 0),
                bx(-hs + 3, ay + 3, -2, hs - 3, ay + 5, 2, 2),
                bx(-hs + 3, deck_y - 1, -3, hs - 3, deck_y + 1, 3, 1),
                bx(-hs - 3, ay + h, -3, -hs + 3, ay + h + 1, 3, 3),
                bx(hs - 3, ay + h, -3, hs + 3, ay + h + 1, 3, 3),
            ]
        }
        TowerArchetype::GeothermalSpire => vec![
            clamp_box([ax - 5, ay - 2, az - 5], [ax + 5, ay, az + 5], 7),
            clamp_box([ax - 5, ay + 1, az - 5], [ax + 5, ay + h / 3, az + 5], 7),
            clamp_box(
                [ax - 4, ay + h / 3 + 1, az - 4],
                [ax + 4, ay + (2 * h) / 3, az + 4],
                7,
            ),
            clamp_box(
                [ax - 3, ay + (2 * h) / 3 + 1, az - 3],
                [ax + 3, ay + h - 2, az + 3],
                3,
            ),
            clamp_box(
                [ax - 2, ay + h - 1, az - 2],
                [ax + 2, ay + h + 1, az + 2],
                4,
            ),
        ],
        TowerArchetype::ChainSkywatch => {
            let max_hover = (246 - ay - 20).max(16);
            let hover = i64::from(p.main_h).clamp(16, max_hover);
            let bb = ay + hover;
            vec![
                clamp_box([ax - 15, ay - 2, az - 15], [ax - 9, ay + 4, az - 9], 0),
                clamp_box([ax + 9, ay - 2, az - 15], [ax + 15, ay + 4, az - 9], 0),
                clamp_box([ax - 15, ay - 2, az + 9], [ax - 9, ay + 4, az + 15], 0),
                clamp_box([ax + 9, ay - 2, az + 9], [ax + 15, ay + 4, az + 15], 0),
                clamp_box([ax - 1, ay, az - 1], [ax + 1, bb + 2, az + 1], 3),
                clamp_box([ax - 3, bb, az - 3], [ax + 3, bb + 9, az + 3], 1),
                clamp_box([ax - 6, bb + 10, az - 6], [ax + 6, bb + 19, az + 6], 1),
                clamp_box([ax - 9, bb + 12, az], [ax - 7, bb + 17, az], 5),
                clamp_box([ax + 7, bb + 12, az], [ax + 9, bb + 17, az], 6),
            ]
        }
    }
}

fn build_silhouette(site: &PlannedSite) -> Vec<CoarseBox> {
    let [bmin, bmax] = site.bounds;
    let [ax, ay, az] = site.anchor;
    let clamp_box = |min: [i64; 3], max: [i64; 3], shade: u8| CoarseBox {
        min: [
            min[0].clamp(bmin[0], bmax[0]),
            min[1].clamp(bmin[1], bmax[1]),
            min[2].clamp(bmin[2], bmax[2]),
        ],
        max: [
            max[0].clamp(bmin[0], bmax[0]),
            max[1].clamp(bmin[1], bmax[1]),
            max[2].clamp(bmin[2], bmax[2]),
        ],
        shade,
    };
    match site.tier {
        Tier::Wonder => vec![
            clamp_box([ax - 6, ay - 2, az - 6], [ax + 6, ay, az + 6], 0),
            clamp_box([ax - 5, ay + 1, az - 5], [ax + 5, ay + 7, az + 5], 1),
            clamp_box([ax - 5, ay + 8, az - 5], [ax + 5, ay + 8, az + 5], 2),
        ],
        Tier::Village => village_silhouette(site, clamp_box),
        Tier::Tower => tower_silhouette(site, clamp_box),
        Tier::Dungeon => vec![
            clamp_box([ax - 4, ay - 6, az - 4], [ax + 4, ay - 1, az + 4], 1),
            clamp_box([ax - 1, ay, az - 1], [ax + 1, ay + 2, az + 1], 0),
        ],
        Tier::Outpost => vec![
            clamp_box([ax - 2, ay - 1, az - 2], [ax + 2, ay, az + 2], 0),
            clamp_box([ax - 2, ay + 1, az - 2], [ax + 2, ay + 4, az + 2], 1),
        ],
    }
}

/// 查询水平矩形 `[min_x, min_z, max_x, max_z]`（含边界）内所有满足 `tier <= max_tier` 的站点摘要。
///
/// 全程仅调用纯函数 `HeightSource` / `ClimateSource`，不加载或生成任何区块。
pub fn sites_in_rect(
    seed: i64,
    height: &dyn HeightSource,
    climate: &dyn ClimateSource,
    exclusions: &ExclusionSet,
    rect: [i64; 4],
    max_tier: u8,
) -> Vec<SiteSummary> {
    let [x0, z0, x1, z1] = [
        rect[0].min(rect[2]),
        rect[1].min(rect[3]),
        rect[0].max(rect[2]),
        rect[1].max(rect[3]),
    ];
    let ctx = PlanCtx {
        seed,
        height,
        climate,
        exclusions,
    };
    sites_in_padded_rect(&ctx, x0, z0, x1, z1)
        .into_iter()
        .filter(|s| (s.tier as u8) <= max_tier && s.overlaps_rect_xz(x0, z0, x1, z1))
        .map(|s| SiteSummary {
            id: s.id,
            tier: s.tier as u8,
            archetype: s.archetype,
            anchor: s.anchor,
            bounds: s.bounds,
            silhouette: build_silhouette(&s),
        })
        .collect()
}
