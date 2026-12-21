use super::entry;
use mw_machine::industry_misc_later::lines::*;

#[test]
fn foundry_controller_switches_between_three_processes() {
    assert!(FoundryController::new(2).is_none() && FoundryController::new(7).is_none());
    let mut c = FoundryController::new(5).unwrap();
    assert_eq!(c.block_id(), "base:foundry_controller_t5");
    assert_eq!(c.mode(), "melt");
    for m in ["alloy", "cast", "melt"] {
        assert!(c.set_mode(m));
        assert_eq!(c.mode(), m);
    }
    assert!(!c.set_mode("press"));
    assert_eq!(c.mode(), "melt");
    for t in 3..=6u8 {
        assert_eq!(entry(&format!("base:foundry_controller_t{t}"))["tier"], t);
    }
}

#[test]
fn casing_below_the_component_tier_does_not_start_the_line() {
    assert!(ComponentLine::new(2, 3).is_none() && ComponentLine::new(8, 3).is_none());
    assert!(ComponentLine::new(4, 0).is_none() && ComponentLine::new(4, 8).is_none());
    let line = ComponentLine::new(4, 3).unwrap();
    assert_eq!(line.controller_id(), "base:component_line_controller_t4");
    assert_eq!(line.max_component_tier(), 3);
    assert!(line.can_make(1) && line.can_make(3));
    assert!(!line.can_make(4) && !line.can_make(0));
    assert_eq!(casing_id(7).unwrap(), "base:line_casing_t7");
    assert_eq!(casing_id(0), None);
    assert_eq!(casing_id(8), None);
    for t in 1..=7u8 {
        assert_eq!(
            entry(&casing_id(t).unwrap())["fields"]["max_component_tier"],
            t
        );
    }
    assert_eq!(COMPONENTS.len(), 5);
}

#[test]
fn a_batch_is_four_pieces_with_ten_percent_less_material() {
    assert_eq!(PIECES_PER_BATCH, 4);
    // By hand 4 pieces at 5 each take 20; the line takes 90% = 18.
    assert_eq!(ComponentLine::batch_cost(5), 18);
    // 10 each by hand is 40; the line takes 36.
    assert_eq!(ComponentLine::batch_cost(10), 36);
    // 1 each is 4; 90% is 3.6, rounded up to 4 so the line never takes less.
    assert_eq!(ComponentLine::batch_cost(1), 4);
    assert_eq!(ComponentLine::batch_cost(0), 0);
    let e = entry("base:component_line_controller_t3");
    assert_eq!(e["fields"]["batch_pieces"], 4);
    assert_eq!(e["fields"]["saving_percent"], 10);
}

#[test]
fn reinforced_glass_reaches_port_tiers_two_four_six_seven() {
    // Table: glass 1 supports up to t2, 2 to t4, 3 to t6, 4 to t7.
    for (glass, reach) in [(1u8, 2u8), (2, 4), (3, 6), (4, 7)] {
        for port in 1..=7u8 {
            assert_eq!(glass_supports(glass, port), port <= reach, "{glass} {port}");
        }
        let e = entry(&glass_id(glass).unwrap());
        assert_eq!(e["fields"]["supports_port_tier_max"], reach);
        assert_eq!(e["tier"], glass);
    }
    assert!(!glass_supports(0, 1) && !glass_supports(5, 1));
    assert_eq!(glass_id(5), None);
}
