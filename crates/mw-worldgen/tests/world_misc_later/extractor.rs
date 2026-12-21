use mw_worldgen::world_misc_later::extractor::*;

#[test]
fn filter_whitelist_and_blacklist_keep_order_and_close_gaps() {
    let all = ["iron", "copper", "tin", "gold"];
    assert_eq!(
        filtered_sequence(&all, &["copper", "gold"], Mode::Whitelist),
        vec!["copper", "gold"]
    );
    assert_eq!(
        filtered_sequence(&all, &["copper"], Mode::Blacklist),
        vec!["iron", "tin", "gold"]
    );
    assert!(filtered_sequence(&all, &[], Mode::Whitelist).is_empty());
    assert_eq!(filtered_sequence(&all, &[], Mode::Blacklist).len(), 4);
}

#[test]
fn status_panel_lists_counted_and_missing() {
    let rows = status(&[("iron", 5, 2), ("tin", 3, 1)], 2);
    assert_eq!(
        rows[0],
        Row::Counted {
            kind: "iron".into(),
            weight: 5
        }
    );
    assert_eq!(
        rows[1],
        Row::Missing {
            kind: "tin".into(),
            need_level: 2
        }
    );
    assert!(first_extractor_trophy(true, true) && !first_extractor_trophy(true, false));
}
