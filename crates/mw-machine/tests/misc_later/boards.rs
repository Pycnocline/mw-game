use super::entry;
use mw_machine::industry_misc_later::board::*;

#[test]
fn carrier_changes_at_generation_two() {
    assert_eq!(Carrier::of(1), Carrier::Substrate);
    assert_eq!(Carrier::of(2), Carrier::EtchedBoard);
    assert_eq!(Carrier::of(5), Carrier::EtchedBoard);
    assert_eq!(Carrier::Substrate.id(), "base:substrate");
    assert_eq!(Carrier::EtchedBoard.id(), "base:etched_board");
    assert_eq!(entry("base:etched_board")["fields"]["from_generation"], 2);
    assert_eq!(
        entry("base:etched_board")["fields"]["made_with"],
        "base:acid"
    );
}

#[test]
fn smd_part_replaces_discrete_from_generation_two_only_when_in_stock() {
    assert_eq!(part_for(1, true), Part::Discrete);
    assert_eq!(part_for(2, true), Part::Smd);
    // Old recipes keep working when there is no stock of the new part.
    assert_eq!(part_for(2, false), Part::Discrete);
    assert_eq!(smd_made(1), 8);
    assert_eq!(smd_made(5), 40);
    let e = entry("base:smd_part");
    assert_eq!(e["fields"]["batch_pieces"], 8);
    assert_eq!(e["fields"]["old_recipes_still_work"], true);
}

#[test]
fn etching_is_limited_by_substrates_or_acid() {
    assert_eq!(etched_boards(10, 1_000, 50), 10);
    assert_eq!(etched_boards(10, 120, 50), 2);
    assert_eq!(etched_boards(0, 1_000, 50), 0);
    assert_eq!(etched_boards(7, 0, 50), 0);
}
