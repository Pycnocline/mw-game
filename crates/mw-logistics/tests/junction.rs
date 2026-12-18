use mw_logistics::junction::Junction;
use mw_logistics::Blocked;

const IRON: u32 = 1;
const COPPER: u32 = 2;
const COAL: u32 = 3;

#[test]
fn splitter_rotates_and_skips_a_full_exit() {
    let mut j = Junction::new(3);
    let open = |_: usize| true;
    let picks: Vec<_> = (0..5).map(|_| j.choose(IRON, &open).unwrap()).collect();
    assert_eq!(picks, [0, 1, 2, 0, 1]);

    let mut j = Junction::new(3);
    let no_mid = |e: usize| e != 1;
    assert_eq!(j.choose(IRON, &|_| true), Ok(0));
    assert_eq!(j.choose(IRON, &no_mid), Ok(2));
    assert_eq!(j.choose(IRON, &no_mid), Ok(0));
}

#[test]
fn sorter_sends_listed_items_to_their_exit_and_the_rest_to_unlisted() {
    let mut j = Junction::new(3);
    assert!(j.set_list(0, vec![IRON]));
    assert!(j.set_list(1, vec![COPPER]));
    let open = |_: usize| true;
    let picks: Vec<_> = [IRON, COPPER, COAL, IRON]
        .iter()
        .map(|&i| j.choose(i, &open).unwrap())
        .collect();
    assert_eq!(picks, [0, 1, 2, 0]);
}

#[test]
fn nothing_is_dropped_when_no_exit_can_take_the_packet() {
    let mut j = Junction::new(2);
    j.set_list(0, vec![IRON]);
    j.set_list(1, vec![IRON]);
    // Copper has no listed exit and no unlisted exit exists.
    assert_eq!(j.choose(COPPER, &|_| true), Err(Blocked::NoRoute));
    // Listed exits exist but are full: wait, do not fall back to others.
    assert_eq!(j.choose(IRON, &|_| false), Err(Blocked::ReceiverFull));
    assert!(!j.set_list(0, vec![1, 2, 3, 4, 5, 6, 7]));
}
