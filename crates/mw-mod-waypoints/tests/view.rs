//! 单机个人视图：按名字读写、维度隔离、家的外部来源与存档往返。
use mw_mod_waypoints::{PlayerView, Point, STATE_DOMAIN};
use mw_runtime::Coord;

const MAIN: &str = "base-overworld";
const NETHER: &str = "base-nether";

fn view() -> PlayerView {
    PlayerView::new(1, MAIN, false)
}

#[test]
fn names_are_matched_without_case_or_extra_spaces_and_listed_in_order() {
    let mut v = view();
    v.add("Iron  Cave", [1, 2, 3]).unwrap();
    v.add("farm", [4, 5, 6]).unwrap();
    assert_eq!(
        v.find("iron cave"),
        Some(Point {
            name: "Iron Cave".into(),
            pos: [1, 2, 3]
        })
    );
    // 同名覆盖：只剩一个 farm，排在后面。
    v.add("FARM", [7, 8, 9]).unwrap();
    let names: Vec<_> = v.list().into_iter().map(|p| (p.name, p.pos)).collect();
    assert_eq!(
        names,
        [
            ("Iron Cave".to_string(), [1, 2, 3]),
            ("FARM".to_string(), [7, 8, 9])
        ]
    );
    assert!(v.add("   ", [0, 0, 0]).is_err());
    assert!(v.remove("iron cave"));
    assert!(!v.remove("iron cave"));
}

#[test]
fn each_dimension_has_its_own_waypoints_and_home() {
    let mut v = view();
    v.add("base", [1, 1, 1]).unwrap();
    v.set_home([9, 9, 9]).unwrap();
    v.enter(NETHER);
    assert!(v.list().is_empty() && v.home.is_none());
    v.add("fort", [5, 6, 7]).unwrap();
    v.set_home([2, 2, 2]).unwrap();
    v.enter(MAIN);
    assert_eq!((v.find("fort"), v.home), (None, Some([9, 9, 9])));
    v.enter(NETHER);
    assert_eq!(v.home, Some([2, 2, 2]));
    assert_eq!(v.dim(), NETHER);
}

#[test]
fn an_external_main_home_is_not_stored_in_the_domain() {
    let mut v = PlayerView::new(1, MAIN, true);
    v.set_main_home(Some([3, 4, 5]));
    assert_eq!(v.home, Some([3, 4, 5]));
    v.set_home([6, 7, 8]).unwrap();
    assert_eq!(v.home, Some([6, 7, 8]));
    assert!(v.take_save().is_none(), "没有写进路标域，所以没有要存的");
    v.enter(NETHER);
    v.set_home([1, 1, 1]).unwrap();
    v.enter(MAIN);
    assert_eq!(v.home, Some([6, 7, 8]), "回主维度取外部的家");
    assert!(v.snapshot().home(1, MAIN).is_none());
    assert_eq!(v.snapshot().home(1, NETHER), Some((1, 1, 1)));
}

#[test]
fn saves_only_when_dirty_and_round_trips() {
    let mut v = view();
    assert!(v.take_save().is_none());
    v.add("a", [1, 2, 3]).unwrap();
    v.record_death([4, 5, 6]).unwrap();
    let bytes = v.take_save().expect("有改动");
    assert!(v.take_save().is_none(), "取走后不再脏");
    let mut back = view();
    back.load(Some(&bytes)).unwrap();
    let got: Vec<_> = back.list().into_iter().map(|p| p.name).collect();
    assert_eq!(got, ["a", "死亡点 1"]);
    assert!(back.load(Some(&bytes[..3])).is_err());
    assert_eq!(back.list().len(), 2, "读失败保持原状");
    back.load(None).unwrap();
    assert!(back.list().is_empty());
}

#[test]
fn the_save_domain_name_is_a_legal_store_domain() {
    assert!(!STATE_DOMAIN.contains(':'));
}

#[test]
fn waypoints_at_the_ends_of_the_coordinate_range_survive_save_and_load() {
    let at = [Coord::MAX, 64, Coord::MIN];
    let mut v = view();
    v.add("far", at).unwrap();
    v.set_home(at).unwrap();
    let bytes = v.take_save().unwrap();
    let mut back = view();
    back.load(Some(&bytes)).unwrap();
    assert_eq!(back.find("far").unwrap().pos, at);
    assert_eq!(back.home, Some(at));
}
