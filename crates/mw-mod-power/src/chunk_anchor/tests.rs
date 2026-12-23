//! 区块锚与方块电网 `Blocks::settle` 结算边界协同的单元测试。

use super::*;
use crate::blocks::Blocks;
use mw_runtime::System;

#[test]
fn host_can_pair_chunk_anchor_with_blocks_settle_boundary() {
    let mut blocks = Blocks::new().unwrap();
    let mut tickets = LoadTickets::default();
    let mut anchors = ChunkAnchors::new();
    let gen_pos = BlockPos::new(0, 0, 0);
    let anchor_pos = BlockPos::new(2, 0, 0);
    blocks.command(0, b"place 0 0 0 base:generator").unwrap();
    blocks.command(0, b"fuel 0 0 0 base:coal 1").unwrap();
    blocks.command(0, b"place 1 0 0 base:cable").unwrap();

    let mut connected = false;
    let _ = blocks.settle(0, vec![anchor_pos], |nodes, _factory| {
        connected = nodes.get(&gen_pos).is_some() && nodes.get(&gen_pos) == nodes.get(&anchor_pos);
    });
    assert!(connected);

    let created = anchors
        .place("overworld", anchor_pos, 7, 0, connected, &mut tickets)
        .unwrap();
    assert_eq!(created.state, AnchorState::Powered);
    assert_eq!(tickets.world_chunk_count(), 27);

    blocks.command(10_000, b"remove 1 0 0").unwrap();
    let mut still_connected = true;
    let _ = blocks.settle(10_000, vec![anchor_pos], |nodes, _factory| {
        still_connected =
            nodes.get(&gen_pos).is_some() && nodes.get(&gen_pos) == nodes.get(&anchor_pos);
    });
    assert!(!still_connected);
    let changes = anchors.sync_dimension("overworld", 10_000, &mut tickets, |_| still_connected);
    assert_eq!(changes.len(), 1);
    assert_eq!(
        changes[0].after,
        AnchorState::Grace {
            unpowered_since_ms: 10_000
        }
    );
    assert_eq!(
        anchors
            .get("overworld", anchor_pos)
            .unwrap()
            .remaining_grace_ms(10_000),
        Some(CHUNK_ANCHOR_GRACE_MS)
    );
}
