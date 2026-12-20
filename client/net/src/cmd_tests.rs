//! 主线程命令到线上命令的映射。

use crate::{AuthorityCommand, SessionCmd};

#[test]
fn inventory_container_pickup_and_break_map_to_their_wire_commands() {
    assert_eq!(
        SessionCmd::Container {
            pos: [1, 2, 3],
            kind: 3,
            slot: 4,
            count: 5,
            expect_rev: 0
        }
        .into_authority(),
        AuthorityCommand::Container {
            pos: [1, 2, 3],
            kind: 3,
            slot: 4,
            count: 5,
            expect_rev: 0
        }
    );
    assert!(matches!(
        SessionCmd::BreakBlock { pos: [0, 1, 0] }.into_authority(),
        AuthorityCommand::Break { pos: [0, 1, 0], .. }
    ));
    assert_eq!(
        SessionCmd::Attack { actor_id: 5 }.into_authority(),
        AuthorityCommand::Attack { actor_id: 5 }
    );
    assert!(matches!(
        SessionCmd::Pickup { drop_id: 9 }.into_authority(),
        AuthorityCommand::Pickup { drop_id: 9, .. }
    ));
}
