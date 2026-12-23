//! 地图与路标后期组玩法验收：读分片，驱动 `tools_map_waypoints_later` 公开接口。
//! 期望值由说明列手工推导。

use mw_coord::Coord;
use mw_items::tools_map_waypoints_later::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn read(path: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/{path}")).unwrap()).unwrap()
}

#[test]
fn shard_covers_plan_exactly() {
    let shard = read("shards/tools-map-waypoints-later/shard.json");
    let plan = read("shard-plan.json");
    let want: BTreeSet<String> = plan["tools-map-waypoints-later"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let entries = shard["entries"].as_array().unwrap();
    let got: BTreeSet<String> = entries
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(got, want);
    assert_eq!(want.len(), 8);
    let tier = |id: &str| entries.iter().find(|e| e["id"] == id).unwrap()["tier"].clone();
    assert_eq!(tier("base:atlas"), 2);
    assert_eq!(tier("base:death_compass"), 2);
    assert_eq!(tier("base:relief_table"), 3);
    let wp = entries
        .iter()
        .find(|e| e["id"] == "base:ui_waypoint_manager")
        .unwrap();
    assert_eq!(wp["fields"]["colors"], WpColor::ALL.len());
}

#[test]
fn map_views_cycle_through_four() {
    assert_eq!(MapView::ALL.len(), 4);
    let mut v = MapView::Day;
    let seen: Vec<MapView> = (0..4)
        .map(|_| {
            let c = v;
            v = v.next();
            c
        })
        .collect();
    assert_eq!(
        seen,
        [
            MapView::Day,
            MapView::Night,
            MapView::Contour,
            MapView::Cave
        ]
    );
    assert_eq!(v, MapView::Day);
}

#[test]
fn chunk_grid_lines_follow_edge() {
    assert_eq!(grid_lines(-5, 20, 8), [0, 8, 16]);
    assert_eq!(grid_lines(-16, -1, 8), [-16, -8]);
    assert_eq!(grid_lines(3, 7, 8), Vec::<i32>::new());
    assert_eq!(grid_lines(9, 1, 8), Vec::<i32>::new());
    assert_eq!(chunk_of(-1, 17, 8), (-1, 2));
    assert_eq!(chunk_of(8, 0, 8), (1, 0));
}

#[test]
fn region_hint_shows_name_and_tier() {
    let rs = vec![
        Region {
            name: "marsh".into(),
            tier: 2,
            bounds: (0, 0, 99, 99),
        },
        Region {
            name: "core".into(),
            tier: 4,
            bounds: (50, 50, 60, 60),
        },
    ];
    let h = region_hint(&rs, 55, 55).unwrap();
    assert_eq!((h.name.as_str(), h.tier), ("marsh", 2));
    assert_eq!(region_hint(&rs, 100, 5), None);
    assert_eq!(region_hint(&rs, 99, 99).unwrap().name, "marsh");
}

fn manager() -> (WaypointManager, [u32; 3]) {
    let mut m = WaypointManager::default();
    let a = m.add("beta", (10, 64, 0), "overworld");
    let b = m.add("alpha", (-3, 64, 4), "nether");
    let c = m.add("charlie", (0, 0, 0), "overworld");
    (m, [a, b, c])
}

fn names(v: Vec<&Waypoint>) -> Vec<&str> {
    v.iter().map(|w| w.name.as_str()).collect()
}

#[test]
fn waypoint_manager_sorts_by_distance_name_dimension() {
    let (m, _) = manager();
    // 自 (0,64,0)：alpha 9+16=25，beta 100，charlie 4096。
    assert_eq!(
        names(m.sorted(SortBy::Distance((0, 64, 0)))),
        ["alpha", "beta", "charlie"]
    );
    assert_eq!(names(m.sorted(SortBy::Name)), ["alpha", "beta", "charlie"]);
    // 维度字典序：nether 在 overworld 前，同维度再按名称。
    assert_eq!(
        names(m.sorted(SortBy::Dimension)),
        ["alpha", "beta", "charlie"]
    );
}

#[test]
fn waypoint_manager_edits_color_icon_enabled() {
    let (mut m, [a, ..]) = manager();
    assert!(m.set_enabled(a, false));
    assert!(m.set_color(a, WpColor::Purple));
    assert!(m.set_icon(a, 7));
    assert!(!m.set_icon(999, 1));
    let w = m.all().iter().find(|w| w.id == a).unwrap();
    assert!(!w.enabled);
    assert_eq!((w.color, w.icon), (WpColor::Purple, 7));
    assert_eq!(WpColor::ALL.len(), 8);
    assert_eq!(WpColor::from_index(7), Some(WpColor::White));
    assert_eq!(WpColor::from_index(8), None);
    assert!(WpColor::ALL
        .iter()
        .all(|c| WpColor::from_index(c.index()) == Some(*c)));
}

#[test]
fn death_points_are_generated_and_clearable() {
    let (mut m, _) = manager();
    m.record_death((5, 70, 5), "overworld");
    m.record_death((9, 12, 9), "nether");
    assert_eq!(m.all().iter().filter(|w| w.death).count(), 2);
    assert_eq!(m.all().len(), 5);
    assert_eq!(m.clear_deaths(), 2);
    assert_eq!(m.all().len(), 3);
    assert_eq!(m.clear_deaths(), 0);
}

#[test]
fn share_code_roundtrips_and_detects_typos() {
    let (mut m, [a, ..]) = manager();
    m.set_color(a, WpColor::Cyan);
    m.set_icon(a, 3);
    let code = encode(m.all().iter().find(|w| w.id == a).unwrap());
    assert!(code.starts_with(SHARE_PREFIX));
    let got = decode(&code).unwrap();
    assert_eq!(
        (
            got.name.as_str(),
            got.pos,
            got.dim.as_str(),
            got.color,
            got.icon
        ),
        ("beta", (10, 64, 0), "overworld", WpColor::Cyan, 3)
    );
    // 抄错一位：校验失败。
    let mut bad = code.clone().into_bytes();
    bad[6] = if bad[6] == b'0' { b'1' } else { b'0' };
    assert_eq!(
        decode(&String::from_utf8(bad).unwrap()),
        Err(ShareError::BadChecksum)
    );
    assert_eq!(decode("Q7-00"), Err(ShareError::BadPrefix));
    assert_eq!(decode("W1-zz"), Err(ShareError::BadText));
}

#[test]
fn teammate_saves_or_uses_temporary_beam() {
    let (m, [a, ..]) = manager();
    let code = encode(m.all().iter().find(|w| w.id == a).unwrap());
    let mut mate = WaypointManager::default();
    let saved = mate.receive(&code, ReceiveAs::Save).unwrap();
    let temp = mate.receive(&code, ReceiveAs::Temporary).unwrap();
    let get = |id| mate.all().iter().find(|w| w.id == id).unwrap();
    assert!(!get(saved).temporary);
    assert!(get(temp).temporary);
    assert_eq!(get(temp).pos, (10, 64, 0));
    assert_eq!(
        mate.receive("W1-", ReceiveAs::Save),
        Err(ShareError::BadText)
    );
}

#[test]
fn atlas_opens_to_position_and_zooms() {
    let pages = vec![
        MapPage {
            center: (0, 0),
            half: 100,
        },
        MapPage {
            center: (150, 0),
            half: 100,
        },
        MapPage {
            center: (1000, 1000),
            half: 100,
        },
    ];
    let mut at = Atlas::new(pages, 4);
    // (120, 0) 同时在页 0 与页 1 内，页 1 中心更近（30 对 120）。
    assert_eq!(at.open_at(120, 0), 1);
    assert_eq!(at.recenter(), Some((150, 0)));
    assert_eq!(at.open_at(1010, 990), 2);
    // 不在任何页内：停在原页。
    assert_eq!(at.open_at(-5000, 0), 2);
    at.set_zoom(9);
    assert_eq!(at.zoom, 4);
    assert!(Atlas::can_share(true));
    assert!(!Atlas::can_share(false));
    assert_eq!(Atlas::new(vec![], 2).recenter(), None);
}

#[test]
fn death_compass_points_at_latest_relic_else_home_without_distance() {
    let from = (0, 0);
    let relics = [(100, (0, -50)), (300, (40, 0)), (200, (0, 50))];
    let r = death_compass(from, &relics, Some((-9, 0))).unwrap();
    assert_eq!(r.target, CompassTarget::Relic((40, 0)));
    assert_eq!(r.octant, Some(2));
    let r = death_compass(from, &[], Some((-9, 0))).unwrap();
    assert_eq!(r.target, CompassTarget::Home((-9, 0)));
    assert_eq!(r.octant, Some(6));
    assert_eq!(death_compass(from, &[], None), None);
    assert_eq!(
        death_compass((3, 3), &[], Some((3, 3))).unwrap().octant,
        None
    );
    // 八向：北、东北、东南、西南、西北。
    let o = |p| death_compass(from, &[(1, p)], None).unwrap().octant;
    assert_eq!(o((3, -10)), Some(0));
    assert_eq!(o((5, -10)), Some(1));
    assert_eq!(o((10, 10)), Some(3));
    assert_eq!(o((-10, 10)), Some(5));
    assert_eq!(o((-10, -10)), Some(7));
    assert_eq!(o((0, 4)), Some(4));
}

#[test]
fn relief_table_shows_only_explored_cells() {
    let explored: BTreeSet<(Coord, Coord)> = [(0, 0), (2, 0), (1, 1), (4, 4)].into_iter().collect();
    let h = |x: Coord, z: Coord| 60 + x * 2 + z;
    let all = relief_samples(&explored, h, (0, 0, 4, 4), 1);
    assert_eq!(all, [(0, 0, 60), (2, 0, 64), (1, 1, 63), (4, 4, 72)]);
    // 缩小到每 2 格采一点：只剩 (0,0)、(2,0)、(4,4)。
    let zoomed = relief_samples(&explored, h, (0, 0, 4, 4), 2);
    assert_eq!(zoomed, [(0, 0, 60), (2, 0, 64), (4, 4, 72)]);
    assert!(relief_samples(&BTreeSet::new(), h, (0, 0, 4, 4), 1).is_empty());
}
