//! 并入管理器规则后的功能：维度、启用、颜色、图标、死亡点、队伍可见与家的回退存储。
use mw_items::tools_map_waypoints_later::WpColor;
use mw_mod_waypoints::{WaypointsSnapshot, BOOK_MAX, DEFAULT_DIM, HOME_MAX};

fn id_of(out: Vec<u8>) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

fn names(s: &WaypointsSnapshot, player: u64, dim: &str) -> Vec<String> {
    s.entries(player, dim)
        .iter()
        .map(|e| e.wp.name.clone())
        .collect()
}

#[test]
fn names_are_unique_per_dimension_and_lists_are_filtered_by_it() {
    let mut s = WaypointsSnapshot::default();
    assert_eq!(id_of(s.apply(1, "@base-nether add 1 2 3 base").unwrap()), 1);
    assert_eq!(id_of(s.apply(1, "add 4 5 6 base").unwrap()), 2);
    // 同维度同名覆盖，另一个维度的同名不动。
    assert_eq!(id_of(s.apply(1, "@base-nether add 7 8 9 BASE").unwrap()), 3);
    assert_eq!(names(&s, 1, "base-nether"), ["BASE"]);
    assert_eq!(s.find(1, "base-nether", "base").unwrap().wp.pos, (7, 8, 9));
    assert_eq!(s.find(1, DEFAULT_DIM, "base").unwrap().wp.id, 2);
    assert!(s.find(1, "base-end", "base").is_none());
    // 按名删除只认当前维度。
    assert!(s.apply(1, "@base-end remove_name base").is_err());
    s.apply(1, "remove_name base").unwrap();
    assert_eq!(names(&s, 1, DEFAULT_DIM), Vec::<String>::new());
    assert_eq!(names(&s, 1, "base-nether"), ["BASE"]);
    assert!(s.apply(1, "@ add 0 0 0 x").is_err(), "空维度标识");
}

#[test]
fn death_marks_keep_the_latest_three_per_dimension_and_can_be_cleared() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "add 0 0 0 家").unwrap();
    for i in 1..=4 {
        s.apply(1, &format!("death {i} 64 {i}")).unwrap();
    }
    s.apply(1, "@base-nether death 9 9 9").unwrap();
    // 第四次时先删最旧的“死亡点 1”，序号接着数。
    assert_eq!(
        names(&s, 1, DEFAULT_DIM),
        ["家", "死亡点 2", "死亡点 3", "死亡点 4"]
    );
    assert_eq!(names(&s, 1, "base-nether"), ["死亡点 1"]);
    let last = s.entries(1, DEFAULT_DIM)[3];
    assert_eq!(
        (last.wp.id, last.wp.pos, last.meta.death),
        (5, (4, 64, 4), true)
    );
    let cleared = s.apply(1, "clear_deaths").unwrap();
    assert_eq!(u32::from_le_bytes(cleared.try_into().unwrap()), 3);
    assert_eq!(names(&s, 1, DEFAULT_DIM), ["家"]);
    assert_eq!(names(&s, 1, "base-nether"), ["死亡点 1"]);
}

#[test]
fn enable_color_and_icon_are_validated_and_stored() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "add 0 0 0 甲").unwrap();
    s.apply(1, "color 1 3").unwrap();
    s.apply(1, "icon 1 65535").unwrap();
    s.apply(1, "enable 1 0").unwrap();
    let m = s.entries(1, DEFAULT_DIM)[0].meta.clone();
    assert_eq!((m.color, m.icon, m.enabled), (WpColor::Green, 65535, false));
    assert!(s.apply(1, "color 1 8").is_err());
    assert!(s.apply(1, "icon 1 65536").is_err());
    assert!(s.apply(1, "enable 1 2").is_err());
    assert!(s.apply(1, "color 9 1").is_err(), "不存在的编号");
    assert!(s.apply(2, "color 1 1").is_err(), "别人的编号");
}

#[test]
fn team_entries_list_only_enabled_team_waypoints_of_the_given_mates() {
    let mut s = WaypointsSnapshot::default();
    for (p, name) in [(1, "a"), (2, "b"), (3, "c"), (3, "d")] {
        s.apply(p, &format!("add 0 0 0 {name}")).unwrap();
    }
    s.apply(1, "team 1 1").unwrap();
    s.apply(3, "team 1 1").unwrap();
    s.apply(3, "team 2 1").unwrap();
    s.apply(3, "enable 2 0").unwrap();
    let got: Vec<_> = s
        .team_entries(&[3, 1, 2], DEFAULT_DIM)
        .iter()
        .map(|(p, e)| (*p, e.wp.name.clone()))
        .collect();
    assert_eq!(got, [(1, "a".to_string()), (3, "c".to_string())]);
    assert!(s.team_entries(&[2], DEFAULT_DIM).is_empty());
    assert!(s.team_entries(&[1], "base-nether").is_empty());
}

#[test]
fn home_fallback_is_per_dimension_with_a_cap() {
    let mut s = WaypointsSnapshot::default();
    s.apply(1, "home 1 2 3").unwrap();
    s.apply(1, "@base-nether home 4 5 6").unwrap();
    assert_eq!(s.home(1, DEFAULT_DIM), Some((1, 2, 3)));
    assert_eq!(s.home(1, "base-nether"), Some((4, 5, 6)));
    assert_eq!(s.home(2, DEFAULT_DIM), None);
    s.apply(1, "home_clear").unwrap();
    assert_eq!(s.home(1, DEFAULT_DIM), None);
    // 已有 1 个（下界），再补到 HOME_MAX 个，第 HOME_MAX+1 个被拒，覆盖已有的不算新增。
    for i in 1..HOME_MAX {
        s.apply(1, &format!("@d{i} home 0 0 0")).unwrap();
    }
    assert!(s.apply(1, "@one-more home 0 0 0").is_err());
    s.apply(1, "@d1 home 7 7 7").unwrap();
    assert_eq!(s.home(1, "d1"), Some((7, 7, 7)));
}

#[test]
fn death_marks_count_against_the_cap_and_the_state_round_trips() {
    let mut s = WaypointsSnapshot::default();
    for i in 0..BOOK_MAX {
        s.apply(1, &format!("add {i} 0 0 p{i}")).unwrap();
    }
    assert!(s.apply(1, "death 0 0 0").is_err());
    s.apply(1, "remove 1").unwrap();
    s.apply(1, "death 5 6 7").unwrap();
    s.apply(1, "color 2 5").unwrap();
    s.apply(1, "team 2 1").unwrap();
    s.apply(1, "select 2").unwrap();
    s.apply(1, "home -1 -2 -3").unwrap();
    let bytes = s.save();
    let back = WaypointsSnapshot::open(Some(&bytes)).unwrap();
    assert_eq!(back.save(), bytes);
    assert_eq!(back.selected[&1], 2);
    assert_eq!(back.home(1, DEFAULT_DIM), Some((-1, -2, -3)));
    let e = back.entries(1, DEFAULT_DIM);
    assert_eq!((e[0].meta.color, e[0].wp.team), (WpColor::Blue, true));
    assert!(e.last().unwrap().meta.death);
    assert!(WaypointsSnapshot::open(Some(&bytes[..bytes.len() - 1])).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(WaypointsSnapshot::open(Some(&extra)).is_err());
    assert!(WaypointsSnapshot::open(None).unwrap().books.is_empty());
}
