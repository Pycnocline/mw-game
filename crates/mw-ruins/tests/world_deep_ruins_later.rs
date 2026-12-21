//! 分层遗迹后期内容组验收：读分片，驱动 `world_deep_ruins_later`。期望值按 Issue 说明列手工推导。

use mw_ruins::world_deep_ruins_later::*;
use std::collections::BTreeSet;

fn data(name: &str) -> String {
    std::fs::read_to_string(format!(
        "{}/../mw-content/data/{name}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

fn shard_ids(text: &str) -> BTreeSet<String> {
    text.split("\"id\": \"")
        .skip(1)
        .map(|s| s[..s.find('"').unwrap()].to_owned())
        .collect()
}

fn plan_ids(text: &str, group: &str) -> BTreeSet<String> {
    let rest = &text[text.find(&format!("\"{group}\": [")).unwrap()..];
    let body = &rest[rest.find('[').unwrap() + 1..];
    body[..body.find(']').unwrap()]
        .split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn shard_ids_equal_plan() {
    let s = shard_ids(&data("shards/world-deep-ruins-later/shard.json"));
    assert_eq!(
        s,
        plan_ids(&data("shard-plan.json"), "world-deep-ruins-later")
    );
    assert_eq!(s.len(), 6);
}

#[test]
fn layer_map_shows_doors_not_contents() {
    for l in 1..=4 {
        let v = read_layer_map(l).unwrap();
        assert!(v.shows_doors && !v.shows_contents && v.layer == l);
    }
    assert!(read_layer_map(0).is_none() && read_layer_map(5).is_none());
}

#[test]
fn hidden_door_layer_2_down_found_only_by_probe() {
    assert!(!hidden_door_possible(1));
    assert!(hidden_door_possible(2) && hidden_door_possible(4));
    assert!(hidden_door_found(3, true));
    assert!(!hidden_door_found(3, false));
    assert!(!hidden_door_found(1, true));
    assert!(!hidden_door_holds_exclusive_reward());
}

#[test]
fn compass_points_to_nearest_within_256() {
    let from = [0, 0];
    // 东 100、北 200：最近的是东边那个。
    let r = [[100, 0], [0, 200]];
    assert_eq!(compass_bearing(from, &r), Some(Bearing(0)));
    // 正好 256 格仍算；257 格不算。
    assert_eq!(compass_bearing(from, &[[0, 256]]), Some(Bearing(2)));
    assert_eq!(compass_bearing(from, &[[0, 257]]), None);
    assert_eq!(compass_bearing(from, &[]), None);
    // 八向：西南、东北。
    assert_eq!(compass_bearing(from, &[[-50, -50]]), Some(Bearing(5)));
    assert_eq!(compass_bearing(from, &[[50, 50]]), Some(Bearing(1)));
    assert_eq!(compass_bearing(from, &[[-80, 0]]), Some(Bearing(4)));
    assert_eq!(compass_bearing(from, &[[0, -80]]), Some(Bearing(6)));
}

#[test]
fn far_archive_marks_three_in_ring() {
    let d = |x, z, m| Deposit {
        pos: [x, z],
        main_ore: m,
    };
    let list = [
        d(500, 0, 1),  // 太近
        d(1024, 0, 2), // 边界含
        d(0, 1500, 3),
        d(-1700, 0, 4),
        d(2048, 0, 5), // 边界含，但是第 4 近
        d(3000, 0, 6), // 太远
    ];
    let got = far_archive_marks([0, 0], &list);
    let ores: Vec<u32> = got.iter().map(|x| x.main_ore).collect();
    assert_eq!(ores, vec![2, 3, 4]);
    assert_eq!(far_archive_marks([0, 0], &list[..2]).len(), 1);
    assert!(far_archive_marks([0, 0], &[d(1023, 0, 9)]).is_empty());
}

#[test]
fn deep_archive_raises_to_level_two() {
    assert_eq!(deep_archive_upgrade(0), 2);
    assert_eq!(deep_archive_upgrade(1), 2);
    assert_eq!(deep_archive_upgrade(3), 3);
}

#[test]
fn deep_trophy_once_on_layer_four() {
    assert!(deep_trophy_fires(4, true, false));
    assert!(!deep_trophy_fires(4, true, true));
    assert!(!deep_trophy_fires(4, false, false));
    assert!(!deep_trophy_fires(3, true, false));
}
