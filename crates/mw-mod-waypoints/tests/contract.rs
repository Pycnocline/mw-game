//! 路标域：命令、玩家隔离、覆盖同名、上限与读档往返。
use mw_mod_waypoints::{WaypointsModule, WaypointsSnapshot, BOOK_MAX, WAYPOINTS_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build() -> World {
    let mut set = ModuleSet::new();
    set.add(WaypointsModule);
    set.build(WorldConfig {
        seed: 3,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(WAYPOINTS_ID).unwrap();
    w.submit(RawCmd {
        target: WAYPOINTS_ID.into(),
        player,
        op: expected_revision + 1,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    })
    .map(|r| r.output)
    .map_err(|e| format!("{e:?}"))
}

fn id_of(out: Vec<u8>) -> u32 {
    u32::from_le_bytes(out.try_into().unwrap())
}

fn snap(w: &World) -> &WaypointsSnapshot {
    w.snapshot::<WaypointsSnapshot>().unwrap().1
}

#[test]
fn ids_count_up_per_player_and_players_do_not_see_each_other() {
    let mut w = build();
    assert_eq!(id_of(run(&mut w, 1, "add 1 2 3 家").unwrap()), 1);
    assert_eq!(id_of(run(&mut w, 1, "add 4 5 6 base camp").unwrap()), 2);
    assert_eq!(id_of(run(&mut w, 2, "add 0 0 0 矿洞").unwrap()), 1);
    let s = snap(&w);
    let mine = s.books[&1].all();
    assert_eq!(mine.len(), 2);
    assert_eq!(
        (mine[1].name.as_str(), mine[1].pos),
        ("base camp", (4, 5, 6))
    );
    assert_eq!(s.books[&2].all().len(), 1);
    assert!(run(&mut w, 2, "remove 2").is_err(), "别人的编号不能删");
}

#[test]
fn a_same_name_replaces_the_old_waypoint_ignoring_case() {
    let mut w = build();
    run(&mut w, 1, "add 4 5 6 Base Camp").unwrap();
    let id = id_of(run(&mut w, 1, "add 7 8 9 BASE CAMP").unwrap());
    assert_eq!(id, 2, "覆盖得到新编号，编号不复用");
    let book = &snap(&w).books[&1];
    assert_eq!(book.all().len(), 1);
    assert_eq!(book.get(2).unwrap().pos, (7, 8, 9));
    assert!(book.get(1).is_none());
}

#[test]
fn beam_team_select_and_remove_keep_the_compass_target_valid() {
    let mut w = build();
    run(&mut w, 1, "add 1 1 1 甲").unwrap();
    run(&mut w, 1, "add 9 9 9 乙").unwrap();
    run(&mut w, 1, "beam 1 0").unwrap();
    run(&mut w, 1, "team 2 1").unwrap();
    let book = &snap(&w).books[&1];
    assert_eq!(book.beams().len(), 1, "只剩乙有光柱");
    assert_eq!(book.team_visible()[0].name, "乙");
    run(&mut w, 1, "select 2").unwrap();
    assert_eq!(snap(&w).selected[&1], 2);
    assert!(run(&mut w, 1, "select 7").is_err());
    run(&mut w, 1, "remove_name 乙").unwrap();
    assert!(!snap(&w).selected.contains_key(&1), "删掉目标后取消选择");
    assert!(run(&mut w, 1, "beam 1 2").is_err());
    assert!(run(&mut w, 1, "nonsense").is_err());
}

#[test]
fn names_are_cleaned_and_each_book_has_a_cap() {
    let mut w = build();
    assert!(run(&mut w, 1, "add 0 0 0").is_err(), "空名");
    let long = "字".repeat(30);
    run(&mut w, 1, &format!("add 0 0 0 {long}")).unwrap();
    assert_eq!(snap(&w).books[&1].all()[0].name.chars().count(), 24);
    for i in 1..BOOK_MAX {
        run(&mut w, 1, &format!("add {i} 0 0 p{i}")).unwrap();
    }
    assert_eq!(snap(&w).books[&1].all().len(), BOOK_MAX);
    assert!(run(&mut w, 1, "add 0 0 0 满了").is_err());
    run(&mut w, 1, "add 5 5 5 p1").unwrap();
}

#[test]
fn the_domain_round_trips_through_a_store_with_the_same_digest() {
    let mut w = build();
    run(&mut w, 1, "add 1 2 3 甲").unwrap();
    run(&mut w, 1, "add 4 5 6 乙").unwrap();
    run(&mut w, 1, "remove 1").unwrap();
    run(&mut w, 1, "select 2").unwrap();
    run(&mut w, 7, "add -1 -2 -3 远").unwrap();
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut next = build();
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    let book = &snap(&next).books[&1];
    assert_eq!(book.last_id(), 2);
    assert_eq!(snap(&next).selected[&1], 2);
    // 读回后继续发号，不复用已删的 1。
    assert_eq!(id_of(run(&mut next, 1, "add 0 0 0 丙").unwrap()), 3);
}
