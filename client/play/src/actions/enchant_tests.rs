//! 单机铭刻附魔接线与 `PlayerHost` 进度持久化回归测试。

use crate::player_host::PlayerHost;
use crate::survival::Mode;
use mw_actions::enchant::EnchantOp;
use mw_items::{ItemStack, PlayerInv, PlayerProgress};
use mw_world::{BlockPos, BlockRegistry};
use std::sync::Arc;

#[test]
fn player_host_progress_round_trips_and_reads_legacy_json() {
    let (items, _) = crate::default_items().unwrap();
    let mut creative = PlayerInv::new();
    creative.sync(&items);
    let mut host = PlayerHost::new(Arc::new(items), creative);

    // 默认全零进度省略 progress 字段以兼容旧档。
    let legacy = host.encode();
    assert!(!legacy.contains("\"progress\""));

    let mut prog = PlayerProgress::default();
    prog.award_xp(125);
    prog.spend_xp(35);
    prog.bump_ench_nonce();
    host.set_progress(prog);
    let encoded = host.encode();
    assert!(encoded.contains("\"progress\""));

    let (items2, _) = crate::default_items().unwrap();
    let mut creative2 = PlayerInv::new();
    creative2.sync(&items2);
    let mut loaded = PlayerHost::new(Arc::new(items2), creative2);
    loaded.decode(&encoded).unwrap();
    assert_eq!(loaded.progress(), prog);
    loaded.decode(&legacy).unwrap();
    assert_eq!(loaded.progress(), PlayerProgress::default());
}

#[test]
fn singleplayer_preview_and_inscribe_are_deterministic_and_atomic() {
    let mut game = crate::VoxelGame::new(2739, Default::default()).unwrap();
    let table_id = game
        .registry()
        .lookup(mw_sandbox::enchant::INSCRIPTION_TABLE)
        .unwrap();
    let shelf_id = game
        .registry()
        .lookup(mw_sandbox::enchant::ARCHIVE_SHELF)
        .unwrap();
    let table_pos = [1, 64, 1];
    let origin = BlockPos::new(table_pos[0], table_pos[1], table_pos[2]);
    game.dim
        .streamer
        .world_mut()
        .insert_chunk(origin.chunk(), mw_world::Chunk::default());
    let _ = game.set_block(origin, table_id);
    let _ = game.set_block(
        BlockPos::new(table_pos[0] + 2, table_pos[1], table_pos[2]),
        shelf_id,
    );
    assert_eq!(game.block(origin), Some(table_id));

    let (items, _) = crate::default_items().unwrap();
    let items = Arc::new(items);
    let mut creative = PlayerInv::new();
    creative.sync(&items);
    let mut player = PlayerHost::new(items.clone(), creative);
    player
        .inv_mut()
        .inv
        .set(0, Some(ItemStack::new(items.id("iron_pick").unwrap(), 1)));
    for (slot, mat) in [
        (1, "fiber"),
        (2, "quartz"),
        (3, "coal"),
        (4, "copper_ingot"),
    ] {
        player
            .inv_mut()
            .inv
            .set(slot, Some(ItemStack::new(items.id(mat).unwrap(), 16)));
    }

    // 历练不足时安全拒绝，零扣料、nonce 不变。
    let err = game.run_enchant_op(
        &EnchantOp::Inscribe {
            table_pos,
            slot: 0,
            route_index: 0,
            world_seed: game.seed() as u64,
        },
        &mut player.survival(),
    );
    assert!(err.is_err());
    assert_eq!(player.inv().inv.count(items.id("fiber").unwrap()), 16);
    assert_eq!(game.player_progress().ench_nonce, 0);

    // 补充历练后预览并铭刻成功。
    game.award_player_xp(200);
    let (res, offers) = game
        .preview_enchant(table_pos, 0, player.inv(), Mode::Survival)
        .unwrap();
    assert_eq!(res.total_power, 3);
    assert!(!offers.is_empty());

    let out = game
        .run_enchant_op(
            &EnchantOp::Inscribe {
                table_pos,
                slot: 0,
                route_index: 0,
                world_seed: game.seed() as u64,
            },
            &mut player.survival(),
        )
        .unwrap();
    let pick = player.inv().inv.get(0).unwrap();
    assert_eq!(
        items.entry(pick, "ench.v1").unwrap(),
        out.resulting_ench.unwrap()
    );
    assert_eq!(game.player_progress().ench_nonce, 1);
    assert_eq!(game.player_progress().xp, 200 - offers[0].xp_cost);
}
