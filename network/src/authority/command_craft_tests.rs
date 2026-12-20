//! 合成与背包类命令编码：字节按 `command_craft` 的表手写，往返、拒绝尾随与截断，
//! 以及“使用方块”带放置环境时的兼容编码（不带环境的字节与旧版相同）。

use super::command::{AuthorityCommand, LOOK_NONE};
use mw_world::ChunkPos;

#[test]
fn craft_commands_have_the_documented_fixed_layouts() {
    let samples = [
        (AuthorityCommand::Craft { dim: 3, mode: 1 }, vec![13, 3, 1]),
        (AuthorityCommand::GridClear, vec![14]),
        (
            AuthorityCommand::Throw {
                from: 1,
                count: 0x0102_0304,
                aim: [0x0506, 0x0708],
            },
            vec![15, 1, 4, 3, 2, 1, 6, 5, 8, 7],
        ),
        (
            AuthorityCommand::Palette {
                item: 0x0a0b_0c0d,
                button: 4,
            },
            vec![16, 0x0d, 0x0c, 0x0b, 0x0a, 4],
        ),
    ];
    for (cmd, bytes) in samples {
        assert_eq!(cmd.encode().unwrap(), bytes);
        assert_eq!(AuthorityCommand::decode(&bytes).unwrap(), cmd);
        assert!(AuthorityCommand::decode(&[&bytes[..], &[0]].concat()).is_err());
        if bytes.len() > 1 {
            assert!(AuthorityCommand::decode(&bytes[..bytes.len() - 1]).is_err());
        }
        // 只改自己的背包与合成格：不要区块写权限，回执的区块固定为原点。
        assert_eq!(cmd.grant_chunk(), None);
        assert_eq!(cmd.chunk_pos(), ChunkPos::new(0, 0, 0));
        assert!(cmd.receipt_target_ok(ChunkPos::new(0, 0, 0)));
    }
}

#[test]
fn use_with_a_look_appends_one_byte_and_without_one_keeps_the_old_frame() {
    let plain = AuthorityCommand::Use {
        pos: [1, 2, 3],
        face: 2,
        hand: 0,
        look: LOOK_NONE,
        expect_chunk_rev: 7,
    };
    let old = plain.encode().unwrap();
    // 标签 3，三个 `i32`，面、手，`u64` 修订：23 字节，与加朝向之前的编码逐字节相同。
    assert_eq!(old.len(), 23);
    assert_eq!(&old[..5], &[3, 1, 0, 0, 0]);
    assert_eq!(&old[13..15], &[2, 0]);
    assert_eq!(&old[15..], &7u64.to_le_bytes());
    assert_eq!(AuthorityCommand::decode(&old).unwrap(), plain);

    let looked = AuthorityCommand::Use {
        pos: [1, 2, 3],
        face: 2,
        hand: 0,
        look: 0x35,
        expect_chunk_rev: 7,
    };
    let new = looked.encode().unwrap();
    assert_eq!(new.len(), 24);
    assert_eq!(&new[..23], &old[..]);
    assert_eq!(new[23], 0x35);
    assert_eq!(AuthorityCommand::decode(&new).unwrap(), looked);
    // 末尾字节写成“不带环境”的值是非规范编码；再多一个字节也拒绝。
    assert!(AuthorityCommand::decode(&[&old[..], &[LOOK_NONE]].concat()).is_err());
    assert!(AuthorityCommand::decode(&[&new[..], &[0]].concat()).is_err());
}
