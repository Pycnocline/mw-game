//! 体征与饮食域状态的文本互认与读档语义。

use super::LifeDomains;
use mw_diet::Intensity;

#[test]
fn vitals_text_is_the_legacy_two_columns() {
    let mut dom = LifeDomains::new();
    assert_eq!(dom.vitals_text(), "20 15000");
    dom.restore_vitals("13 4000", 5);
    assert_eq!(dom.vitals_text(), "13 4000");
    // 原文件首行可带个人重生点，由读取方剥掉；这里只认两列数字。
    dom.restore_vitals("nonsense", 6);
    assert_eq!(dom.vitals_text(), "13 4000", "读不懂时保持原状");
    dom.restore_vitals("0 5", 7);
    assert_eq!(
        dom.vitals_text(),
        "13 4000",
        "生命为 0 的存档不当作尸体读入"
    );
}

#[test]
fn restoring_vitals_clears_a_stale_dead_flag() {
    let mut dom = LifeDomains::new();
    dom.restore_vitals("20 15000", 1);
    let rec = dom.rec();
    assert!(!rec.is_dead());
    assert_eq!(rec.snap.dead, rec.snap.health == 0);
}

#[test]
fn diet_text_round_trips_and_corrupt_text_changes_nothing() {
    let mut dom = LifeDomains::new();
    assert_eq!(dom.player_diet().text(), "standard 20");
    assert!(!dom.change_level(Intensity::Strict, false), "强度已统一");
    assert!(dom.restore_diet("standard 7"));
    assert_eq!(dom.player_diet().text(), "standard 7");
    assert!(!dom.restore_diet("nonsense"));
    assert_eq!(dom.player_diet().text(), "standard 7");
    assert!(dom.restore_diet("relaxed 0"));
    assert_eq!(dom.player_diet().text(), "standard 20");
}
