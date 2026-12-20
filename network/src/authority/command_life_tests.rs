//! 生命类命令编码：定长小端、往返、拒绝尾随与截断，以及目标区块与授权。

use super::command::AuthorityCommand;
use mw_world::ChunkPos;

fn samples() -> [AuthorityCommand; 3] {
    [
        AuthorityCommand::Eat { slot: 0x0102 },
        AuthorityCommand::Door {
            lower: [-1, 70, 33],
            expect_chunk_rev: 9,
        },
        AuthorityCommand::Sleep { bed: [16, -1, -17] },
    ]
}

#[test]
fn life_commands_round_trip_with_fixed_little_endian_layout() {
    for cmd in samples() {
        let bytes = cmd.encode().unwrap();
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
        assert!(AuthorityCommand::decode(&[&bytes[..], &[0]].concat()).is_err());
        assert!(AuthorityCommand::decode(&bytes[..bytes.len() - 1]).is_err());
    }
    let [eat, door, sleep] = samples().map(|c| c.encode().unwrap());
    assert_eq!(eat, [10, 0x02, 0x01]);
    assert_eq!(door.len(), 21);
    assert_eq!(&door[..6], &[11, 0xff, 0xff, 0xff, 0xff, 70]);
    assert_eq!(u64::from_le_bytes(door[13..21].try_into().unwrap()), 9);
    assert_eq!(sleep.len(), 13);
    assert_eq!(sleep[0], 12);
    assert_eq!(&sleep[1..5], &16i32.to_le_bytes());
}

#[test]
fn only_door_and_sleep_need_a_chunk_grant_and_the_target_follows_the_block() {
    let [eat, door, sleep] = samples();
    assert_eq!(
        (eat.chunk_pos(), eat.grant_chunk()),
        (ChunkPos::new(0, 0, 0), None)
    );
    assert!(eat.receipt_target_ok(ChunkPos::new(0, 0, 0)));
    // 坐标按向下取整归区块：-1 在区块 -1，33 在区块 2，-17 在区块 -2。
    assert_eq!(door.chunk_pos(), ChunkPos::new(-1, 4, 2));
    assert_eq!(door.grant_chunk(), Some(ChunkPos::new(-1, 4, 2)));
    assert_eq!(sleep.grant_chunk(), Some(ChunkPos::new(1, -1, -2)));
    assert!(sleep.receipt_target_ok(sleep.chunk_pos()));
    assert!(!sleep.receipt_target_ok(ChunkPos::new(0, 0, 0)));
}

#[test]
fn unknown_tags_after_the_life_commands_stay_rejected() {
    assert!(AuthorityCommand::decode(&[18, 0, 0]).is_err());
    assert!(AuthorityCommand::decode(&[10]).is_err());
    assert!(AuthorityCommand::decode(&[11; 20]).is_err());
}

#[test]
fn respawn_is_the_single_tag_17_without_a_target() {
    let bytes = AuthorityCommand::Respawn.encode().unwrap();
    assert_eq!(bytes, [17]);
    assert_eq!(
        AuthorityCommand::decode(&bytes).unwrap(),
        AuthorityCommand::Respawn
    );
    assert!(AuthorityCommand::decode(&[17, 0]).is_err());
    let cmd = AuthorityCommand::Respawn;
    assert_eq!(
        (cmd.chunk_pos(), cmd.grant_chunk()),
        (ChunkPos::new(0, 0, 0), None)
    );
    assert!(cmd.receipt_target_ok(ChunkPos::new(0, 0, 0)));
}
