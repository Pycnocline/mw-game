use super::entry;
use mw_machine::industry_materials_1::Form;
use mw_machine::industry_misc_later::grind::*;

#[test]
fn grindstone_grinds_ore_and_ingots_and_returns_the_loss_as_fines() {
    // An ingot is 4 quarter-shares: 1 powder, nothing lost.
    assert_eq!(
        click(Piece::Form(Form::Ingot)),
        Some(Ground {
            powder: 1,
            fines: 0
        })
    );
    // An ore piece worth 7 quarter-shares: 1 powder and 3 fines.
    assert_eq!(
        click(Piece::Ore(7)),
        Some(Ground {
            powder: 1,
            fines: 3
        })
    );
    assert_eq!(
        click(Piece::Ore(2)),
        Some(Ground {
            powder: 0,
            fines: 2
        })
    );
    // Powder plus fines always add back to the quarter-shares put in.
    let g = click(Piece::Ore(11)).unwrap();
    assert_eq!(g.powder * 4 + g.fines, 11);
}

#[test]
fn grindstone_refuses_plates_wires_and_other_forms() {
    for f in [
        Form::Plate,
        Form::Wire,
        Form::Rod,
        Form::Gear,
        Form::Tube,
        Form::Powder,
        Form::Fines,
    ] {
        assert_eq!(click(Piece::Form(f)), None, "{f:?}");
    }
    let e = entry("base:grindstone");
    assert_eq!(e["tier"], 0);
    assert_eq!(e["fields"]["power"], false);
    assert_eq!(e["fields"]["refuses"], serde_json::json!(["plate", "wire"]));
}

#[test]
fn scrubber_turns_soot_into_carbon_in_whole_batches() {
    // Caller-declared: 5 soot to 2 carbon per batch. 23 soot is 4 batches.
    let s = scrub(23, 5, 2);
    assert_eq!((s.carbon, s.left), (8, 3));
    assert_eq!(scrub(4, 5, 2), Scrubbed { carbon: 0, left: 4 });
    assert_eq!(
        scrub(10, 0, 2),
        Scrubbed {
            carbon: 0,
            left: 10
        }
    );
}

#[test]
fn only_a_spent_rod_gives_its_uranium_back() {
    use mw_machine::industry_misc::source::Rod;
    let rod = Rod {
        initial: 8,
        half_life_ms: 1_000,
    };
    // Strength halves each second: 8, 4, 2, 1, 0 after 4 half-lives.
    assert_eq!(rod.strength(3_000), 1);
    assert_eq!(recover_depleted(rod.strength(3_000), 12), None);
    assert_eq!(rod.strength(4_000), 0);
    assert_eq!(recover_depleted(rod.strength(4_000), 12), Some(12));
    assert_eq!(
        entry("base:source_rod_depleted")["fields"]["conserved"],
        true
    );
}
