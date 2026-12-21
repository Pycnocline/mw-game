use super::wait_code;
use mw_power::{LinkKind, Wait};

#[test]
fn a_full_link_is_named_by_its_kind() {
    let kind = |i| match i {
        0 => Some(LinkKind::Cable { rated_tier: 3 }),
        1 => Some(LinkKind::Remote),
        2 => Some(LinkKind::Terminal { tier: 4 }),
        _ => None,
    };
    assert_eq!(wait_code(Wait::Link(0), kind), 6);
    assert_eq!(wait_code(Wait::Link(1), kind), 7);
    assert_eq!(wait_code(Wait::Link(2), kind), 8);
    assert_eq!(wait_code(Wait::Link(9), kind), 6);
}
