//! 合成与背包类命令从会话命令到线上命令的映射，以及线上字节。

use crate::{AuthorityCommand, SessionCmd, LOOK_NONE};

#[test]
fn craft_grid_clear_throw_and_palette_map_field_for_field() {
    assert_eq!(
        SessionCmd::Craft { dim: 3, mode: 1 }.into_authority(),
        AuthorityCommand::Craft { dim: 3, mode: 1 }
    );
    assert_eq!(
        SessionCmd::GridClear.into_authority(),
        AuthorityCommand::GridClear
    );
    assert_eq!(
        SessionCmd::Throw {
            from: 1,
            count: 2,
            aim: [3, 4]
        }
        .into_authority(),
        AuthorityCommand::Throw {
            from: 1,
            count: 2,
            aim: [3, 4]
        }
    );
    assert_eq!(
        SessionCmd::Palette { item: 9, button: 4 }.into_authority(),
        AuthorityCommand::Palette { item: 9, button: 4 }
    );
}

#[test]
fn use_block_maps_to_a_main_hand_use_and_keeps_the_old_bytes_without_a_look() {
    let plain = SessionCmd::UseBlock {
        pos: [1, 2, 3],
        face: 2,
        look: LOOK_NONE,
    }
    .into_authority();
    assert_eq!(
        plain,
        AuthorityCommand::Use {
            pos: [1, 2, 3],
            face: 2,
            hand: 0,
            look: LOOK_NONE,
            expect_chunk_rev: 0
        }
    );
    // 标签 3 加十二字节坐标、面、手与八字节修订：不带环境时与加朝向之前同为 23 字节。
    assert_eq!(plain.encode().unwrap().len(), 23);
    let looked = SessionCmd::UseBlock {
        pos: [1, 2, 3],
        face: 2,
        look: 0x21,
    }
    .into_authority();
    let bytes = looked.encode().unwrap();
    assert_eq!((bytes.len(), bytes[23]), (24, 0x21));
}
