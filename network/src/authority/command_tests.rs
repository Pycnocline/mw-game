//! 命令编码：新命令的往返、定长与尾随字节，以及既有帧的字节不变。

use super::command::{AuthorityCommand, LOOK_NONE};
use mw_world::ChunkPos;

fn samples() -> Vec<AuthorityCommand> {
    vec![
        AuthorityCommand::Break {
            pos: [-1, 70, 33],
            face: 2,
            expect_chunk_rev: 9,
        },
        AuthorityCommand::Use {
            pos: [5, -6, 7],
            face: 5,
            hand: 0,
            look: LOOK_NONE,
            expect_chunk_rev: 0,
        },
        AuthorityCommand::Pickup {
            drop_id: u64::MAX,
            expect_drop_rev: 3,
        },
        AuthorityCommand::Attack { actor_id: 77 },
        AuthorityCommand::Chip {
            pos: [-1, 2, 70_000],
            from: mw_circuit::ChipSource::Area([3, -4, 5], [6, 7, -8]),
        },
        AuthorityCommand::Chip {
            pos: [1, 2, 3],
            from: mw_circuit::ChipSource::Copy([4, 5, -6]),
        },
    ]
}

#[test]
fn new_commands_round_trip_with_fixed_little_endian_layout() {
    for cmd in samples() {
        let bytes = cmd.encode().unwrap();
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
        // 使用方块可带一个末尾字节（放置环境），所以多出的字节取两个。
        assert!(AuthorityCommand::decode(&[&bytes[..], &[0, 0]].concat()).is_err());
        assert!(AuthorityCommand::decode(&bytes[..bytes.len() - 1]).is_err());
    }
    let brk = samples()[0].encode().unwrap();
    assert_eq!(brk.len(), 22);
    assert_eq!(&brk[..5], &[2, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(brk[13], 2);
    assert_eq!(u64::from_le_bytes(brk[14..22].try_into().unwrap()), 9);
    assert_eq!(samples()[1].encode().unwrap().len(), 23);
    assert_eq!(samples()[2].encode().unwrap().len(), 17);
    // 攻击：标签 7 加八字节小端生物编号。
    assert_eq!(samples()[3].encode().unwrap(), [7, 77, 0, 0, 0, 0, 0, 0, 0]);
}

#[test]
fn targets_and_grants_follow_the_clicked_block() {
    let brk = &samples()[0];
    assert_eq!(brk.chunk_pos(), ChunkPos::new(-1, 4, 2));
    assert_eq!(brk.grant_chunk(), Some(brk.chunk_pos()));
    assert!(brk.receipt_target_ok(brk.chunk_pos()));
    assert!(!brk.receipt_target_ok(ChunkPos::new(0, 0, 0)));
    let pickup = &samples()[2];
    assert_eq!(pickup.grant_chunk(), None);
    assert!(pickup.receipt_target_ok(ChunkPos::new(8, 1, 2)));
    // 攻击没有目标区块：不要区块写权限，回执的区块也不核对。
    let attack = &samples()[3];
    assert_eq!(attack.grant_chunk(), None);
    assert!(attack.receipt_target_ok(ChunkPos::new(-3, 0, 9)));
}

#[test]
fn place_frame_is_unchanged() {
    let cmd = AuthorityCommand::PlaceBlock {
        pos: [1, 2, 3],
        block: "base:stone".into(),
    };
    let bytes = cmd.encode().unwrap();
    assert_eq!(bytes[0], 1);
    assert_eq!(bytes.len(), 1 + 12 + 2 + 10);
    assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
}

#[test]
fn container_frame_is_fixed_little_endian_and_targets_its_chunk() {
    let cmd = AuthorityCommand::Container {
        pos: [-1, 70, 33],
        kind: 3,
        slot: 0x0102,
        count: 0x0a0b_0c0d,
        expect_rev: 7,
    };
    let bytes = cmd.encode().unwrap();
    assert_eq!(bytes.len(), 28);
    assert_eq!(&bytes[..5], &[6, 0xff, 0xff, 0xff, 0xff]);
    assert_eq!(bytes[13], 3);
    assert_eq!(&bytes[14..16], &[0x02, 0x01]);
    assert_eq!(&bytes[16..20], &[0x0d, 0x0c, 0x0b, 0x0a]);
    assert_eq!(u64::from_le_bytes(bytes[20..28].try_into().unwrap()), 7);
    assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
    assert!(AuthorityCommand::decode(&[&bytes[..], &[0]].concat()).is_err());
    assert!(AuthorityCommand::decode(&bytes[..27]).is_err());
    assert_eq!(cmd.chunk_pos(), ChunkPos::new(-1, 4, 2));
    assert_eq!(cmd.grant_chunk(), Some(cmd.chunk_pos()));
    assert!(cmd.receipt_target_ok(cmd.chunk_pos()));
}
