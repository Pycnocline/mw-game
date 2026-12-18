//! Tag name, icon and colour (design sample 8).

use mw_logistics::tag_look::{LookError, TagLook, TagLooks, NAME_MAX};

fn look(name: &str, icon: Option<u16>, color: Option<u8>) -> TagLook {
    TagLook {
        name: name.into(),
        icon,
        color,
    }
}

#[test]
fn named_tag_reads_back_and_unnamed_is_empty() {
    let mut t = TagLooks::default();
    t.set(12, look("铁线", Some(3), Some(5))).unwrap();
    assert_eq!(t.name(12), "铁线");
    assert_eq!(t.look(12, (1, 1)), Some((3, 5)));
    assert_eq!(t.name(13), "");
    assert_eq!(t.look(13, (7, 2)), Some((7, 2)));
}

#[test]
fn partial_choice_falls_back_per_field() {
    let mut t = TagLooks::default();
    t.set(4, look("", Some(9), None)).unwrap();
    assert_eq!(t.look(4, (1, 6)), Some((9, 6)));
}

#[test]
fn too_long_name_is_refused_and_keeps_old_value() {
    let mut t = TagLooks::default();
    t.set(12, look("铁线", Some(3), Some(5))).unwrap();
    let long = "字".repeat(NAME_MAX + 1);
    assert_eq!(
        t.set(12, look(&long, None, None)),
        Err(LookError::NameTooLong)
    );
    assert_eq!(t.name(12), "铁线");
    assert!(t.set(12, look(&"字".repeat(NAME_MAX), None, None)).is_ok());
}

#[test]
fn untagged_has_no_plate_and_cannot_be_styled() {
    let mut t = TagLooks::default();
    assert_eq!(t.set(0, look("x", None, None)), Err(LookError::Untagged));
    assert_eq!(t.look(0, (1, 1)), None);
}

#[test]
fn entries_come_out_in_tag_order() {
    let mut t = TagLooks::default();
    t.set(30, look("b", None, None)).unwrap();
    t.set(2, look("a", None, None)).unwrap();
    let ids: Vec<_> = t.entries().map(|(i, _)| i).collect();
    assert_eq!(ids, vec![2, 30]);
}
