//! 地图与路标玩法验收：读分片，驱动 `tools_map_waypoints` 公开接口。
//! 期望值取自说明列，方位等数值手工推导。

use mw_coord::Coord;
use mw_items::tools_map_waypoints::Bearing::*;
use mw_items::tools_map_waypoints::*;
use serde_json::Value;
use std::collections::BTreeSet;

const ROOT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../mw-content/data");

fn shard() -> Value {
    let p = format!("{ROOT}/shards/tools-map-waypoints/shard.json");
    serde_json::from_str(&std::fs::read_to_string(p).unwrap()).unwrap()
}

fn entry(id: &str) -> Value {
    shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["id"] == id)
        .unwrap()
        .clone()
}

#[test]
fn shard_covers_plan_exactly() {
    let plan: Value =
        serde_json::from_str(&std::fs::read_to_string(format!("{ROOT}/shard-plan.json")).unwrap())
            .unwrap();
    let want: BTreeSet<String> = plan["tools-map-waypoints"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    let have: BTreeSet<String> = shard()["entries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["id"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(have, want);
    assert_eq!(want.len(), 12);
    assert_eq!(entry("base:layer_deathpoint")["fields"]["keep"], DEATH_KEEP);
    assert_eq!(entry("base:signpost")["fields"]["lines"], 3);
    assert_eq!(entry("base:trinket_compass_necklace")["tier"], 2);
}

#[test]
fn bearing_eight_sectors() {
    let o = (0, 64, 0);
    let cases = [
        ((0, 0, -10), N),
        ((10, 0, -10), NE),
        ((10, 0, 0), E),
        ((10, 0, 10), SE),
        ((0, 0, 10), S),
        ((-10, 0, 10), SW),
        ((-10, 0, 0), W),
        ((-10, 0, -10), NW),
        // 5/12 以内算正轴：dx=4,dz=10 为北偏东但不足 22.5 度。
        ((4, 0, -10), N),
        ((5, 0, -10), NE),
        ((10, 0, 4), E),
    ];
    for (to, want) in cases {
        assert_eq!(bearing(o, (to.0, 64, to.2)), Some(want), "{to:?}");
    }
    assert_eq!(bearing(o, (0, 99, 0)), None, "只看水平面");
}

#[test]
fn compass_points_to_spawn_or_selected_waypoint() {
    let mut book = WaypointBook::default();
    let a = book.add("camp", (100, 70, -40));
    let spawn = (0, 64, 0);
    assert_eq!(compass_target(spawn, &book, None), spawn);
    assert_eq!(compass_target(spawn, &book, Some(a)), (100, 70, -40));
    assert_eq!(
        compass_target(spawn, &book, Some(99)),
        spawn,
        "路标已删则回到出生点"
    );
}

#[test]
fn waypoint_beam_and_team_visibility() {
    let mut b = WaypointBook::default();
    let (a, c) = (b.add("a", (1, 0, 1)), b.add("c", (2, 0, 2)));
    assert_eq!((a, c), (1, 2));
    assert_eq!(b.beams().len(), 2);
    b.set_beam(a, false);
    assert_eq!(b.beams().iter().map(|w| w.id).collect::<Vec<_>>(), vec![c]);
    assert!(b.team_visible().is_empty());
    b.set_team(c, true);
    assert_eq!(b.team_visible()[0].name, "c");
    assert!(b.remove(a) && !b.remove(a));
}

#[test]
fn signpost_arrow_fixed_or_follows_waypoint() {
    let mut book = WaypointBook::default();
    let w = book.add("mine", (0, 60, 50));
    let mut sign = Signpost {
        lines: ["north".into(), "".into(), "mine".into()],
        arrow: Arrow::Fixed(NW),
    };
    assert_eq!(sign.shown_arrow((0, 64, 0), &book), Some(NW));
    sign.arrow = Arrow::Waypoint(w);
    assert_eq!(sign.shown_arrow((0, 64, 0), &book), Some(S));
    assert_eq!(sign.shown_arrow((0, 64, 100), &book), Some(N));
    book.remove(w);
    assert_eq!(sign.shown_arrow((0, 64, 0), &book), None);
}

#[test]
fn death_log_keeps_latest_three() {
    let mut d = DeathLog::default();
    for i in 1..=4 {
        d.record((i, 0, 0));
    }
    assert_eq!(d.points(), &[(4, 0, 0), (3, 0, 0), (2, 0, 0)]);
}

#[test]
fn layers_follow_the_register_rules() {
    assert_eq!(
        layer_ore(&[((1, 0, 0), true), ((2, 0, 0), false), ((3, 0, 0), true)]),
        vec![(1, 0, 0), (3, 0, 0)]
    );
    assert_eq!(
        layer_device(&[((0, 0, 0), false), ((1, 0, 0), true)]),
        vec![((0, 0, 0), false), ((1, 0, 0), true)]
    );
    let walked: BTreeSet<Pos> = [(0, 10, 0), (1, 10, 0), (0, 11, 0)].into();
    assert_eq!(layer_cave(&walked, 10), vec![(0, 10, 0), (1, 10, 0)]);
    assert!(layer_cave(&walked, 12).is_empty());
    let mates = [
        Mate {
            pos: (5, 0, 5),
            facing: E,
            online: true,
        },
        Mate {
            pos: (9, 0, 9),
            facing: S,
            online: false,
        },
    ];
    assert_eq!(layer_team(&mates), vec![((5, 0, 5), E)]);
}

#[test]
fn chunk_cache_keeps_color_and_height() {
    let mut c = ChunkCache::new(16);
    assert_eq!(c.chunk_of((0, 0, 0)), (0, 0));
    assert_eq!(c.chunk_of((15, 0, 16)), (0, 1));
    assert_eq!(c.chunk_of((-1, 0, -17)), (-1, -2));
    c.store((0, 1), 0x336699, 72);
    assert_eq!(c.get((0, 1)), Some((0x336699, 72)));
    assert_eq!(c.get((1, 1)), None);
}

#[test]
fn minimap_shows_only_explored_nearby_and_can_close() {
    let explored: BTreeSet<(Coord, Coord)> = [(0, 0), (3, 3), (50, 50)].into();
    let mut book = WaypointBook::default();
    let near = book.add("near", (2, 0, 2));
    book.add("far", (80, 0, 0));
    let mut deaths = DeathLog::default();
    deaths.record((-3, 0, 0));
    deaths.record((200, 0, 0));
    let mut m = Minimap::new(1, 3);
    let v = m.view(&explored, (0, 64, 0), 10, &book, &deaths);
    assert_eq!(v.cells, vec![(0, 0), (3, 3)]);
    assert_eq!(v.waypoints, vec![near]);
    assert_eq!(v.deaths, vec![(-3, 0, 0)]);
    m.zoom_out();
    assert_eq!(m.zoom, 1);
    m.zoom_in();
    m.zoom_in();
    m.zoom_in();
    assert_eq!(m.zoom, 3);
    m.on = false;
    assert_eq!(
        m.view(&explored, (0, 64, 0), 10, &book, &deaths),
        MinimapView::default()
    );
}

#[test]
fn necklace_points_to_nearest_waypoint() {
    let mut book = WaypointBook::default();
    let from = (0, 64, 0);
    assert_eq!(necklace_direction(&book, from), None);
    book.add("east", (30, 0, 0));
    book.add("south", (0, 0, 20));
    assert_eq!(necklace_direction(&book, from), Some(S));
    book.add("tie", (0, 0, -20));
    assert_eq!(
        necklace_direction(&book, from),
        Some(S),
        "距离相同取编号小者"
    );
}

#[test]
fn restore_keeps_ids_and_refuses_unordered_or_out_of_range_lists() {
    let wp = |id| Waypoint {
        id,
        name: format!("p{id}"),
        pos: (id as Coord, 0, 0),
        beam: true,
        team: false,
    };
    // 编号 1 与 4 存在、已发到 5：恢复后新增得 6，且编号 4 仍可查到。
    let mut book = WaypointBook::restore(vec![wp(1), wp(4)], 5).unwrap();
    assert_eq!(book.last_id(), 5);
    assert_eq!(book.get(4).unwrap().pos, (4, 0, 0));
    assert_eq!(book.add("new", (0, 0, 0)), 6);
    assert!(
        WaypointBook::restore(vec![wp(4), wp(1)], 5).is_none(),
        "乱序"
    );
    assert!(
        WaypointBook::restore(vec![wp(2), wp(2)], 5).is_none(),
        "重复"
    );
    assert!(
        WaypointBook::restore(vec![wp(6)], 5).is_none(),
        "超过已发号"
    );
    assert!(
        WaypointBook::restore(vec![wp(0)], 5).is_none(),
        "0 不是有效编号"
    );
    assert!(WaypointBook::restore(vec![], 0).is_some());
}
