//! 生命类命令从会话命令到线上命令的映射。

use crate::{AuthorityCommand, SessionCmd};

#[test]
fn eat_maps_slot() {
    assert_eq!(
        SessionCmd::Eat { slot: 3 }.into_authority(),
        AuthorityCommand::Eat { slot: 3 }
    );
}

#[test]
fn door_maps_without_revision_pin() {
    assert_eq!(
        SessionCmd::Door { lower: [1, 2, 3] }.into_authority(),
        AuthorityCommand::Door {
            lower: [1, 2, 3],
            expect_chunk_rev: 0
        }
    );
}

#[test]
fn sleep_maps_bed() {
    assert_eq!(
        SessionCmd::Sleep { bed: [4, 5, 6] }.into_authority(),
        AuthorityCommand::Sleep { bed: [4, 5, 6] }
    );
}

#[test]
fn respawn_maps_to_the_wire_command() {
    assert_eq!(
        SessionCmd::Respawn.into_authority(),
        AuthorityCommand::Respawn
    );
}
