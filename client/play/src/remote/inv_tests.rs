//! 联机选格与拾取请求：只在服务端背包到达后选格，拾取只问近处并有冷却。

use super::tests::remote;
use super::RemoteCmd;
use crate::RemoteDrop;
use mw_world::{Chunk, ChunkPos};

fn drop_at(id: u64, mm: [i32; 3]) -> RemoteDrop {
    RemoteDrop {
        id,
        pos_mm: mm,
        item: "base:stone".into(),
        count: 1,
    }
}

#[test]
fn selection_is_sent_only_after_the_server_inventory_and_only_on_change() {
    let mut game = remote();
    game.player.hotbar.select(4);
    assert_eq!(game.remote_select_cmd(), None, "背包未到不发");
    game.adopt_server_selection(2);
    assert_eq!(game.player.hotbar.selected(), 2);
    assert_eq!(game.remote_select_cmd(), None);
    game.player.hotbar.select(5);
    assert_eq!(
        game.remote_select_cmd(),
        Some(RemoteCmd::Inv {
            kind: 3,
            slot: 5,
            slot2: 0,
            button: 0
        })
    );
    assert_eq!(game.remote_select_cmd(), None);
}

#[test]
fn pickup_asks_for_near_drops_once_per_cooldown_and_forgets_removed_ones() {
    let mut game = remote();
    let pos = ChunkPos::new(0, 0, 0);
    // 玩家脚底在原点，近处一堆，远处一堆。
    game.apply_remote_scene(
        pos,
        1,
        Chunk::default(),
        [drop_at(7, [500, 600, 500]), drop_at(8, [9_000, 600, 500])],
    );
    assert_eq!(game.remote_pickups(16), [RemoteCmd::Pickup { drop_id: 7 }]);
    assert!(game.remote_pickups(16).is_empty(), "冷却内不重复");
    assert_eq!(
        game.remote_pickups(1_000),
        [RemoteCmd::Pickup { drop_id: 7 }]
    );
    // 掉落被别人捡走后场景不再含它，请求记录随之清掉。
    game.apply_remote_scene(pos, 2, Chunk::default(), [drop_at(8, [9_000, 600, 500])]);
    assert!(game.remote_pickups(16).is_empty());
    game.apply_remote_scene(pos, 3, Chunk::default(), [drop_at(7, [500, 600, 500])]);
    assert_eq!(game.remote_pickups(16), [RemoteCmd::Pickup { drop_id: 7 }]);
}

#[cfg(feature = "factory")]
#[test]
fn open_vacuum_refresh_is_driven_by_nearby_loss_not_motion_or_stale_scenes() {
    use mw_world::{BlockPos, BlockRegistry};
    let mut game = remote();
    let at = BlockPos::new(2, 2, 2);
    let mut chunk = Chunk::default();
    chunk.set(
        at.local(),
        game.registry.lookup(mw_factory_host::VACUUM_BLOCK).unwrap(),
    );
    let mut apply = |revision, drops: Vec<RemoteDrop>| {
        game.apply_remote_scene_for_box(at.chunk(), revision, chunk.clone(), drops, Some(at))
    };
    let near = |x, count| RemoteDrop {
        count,
        ..drop_at(1, [x, 2_000, 2_000])
    };
    let far = drop_at(2, [11_000, 2_000, 2_000]);
    assert!(!apply(1, vec![near(3_000, 5), far]));
    assert!(!apply(2, vec![near(3_500, 5)]));
    assert!(!apply(1, vec![]));
    assert!(apply(3, vec![near(3_500, 2)]));
    assert!(apply(4, vec![]));
    assert!(!apply(5, vec![]));
}

#[cfg(feature = "factory")]
#[test]
fn vacuum_publication_catches_unseen_piles_and_coalesces_with_scene_loss() {
    use mw_world::{BlockPos, BlockRegistry};
    let mut game = remote();
    let at = BlockPos::new(1, 2, 3);
    let other = at.offset([1, 0, 0]);
    let mut chunk = Chunk::default();
    chunk.set(
        at.local(),
        game.registry.lookup(mw_factory_host::VACUUM_BLOCK).unwrap(),
    );
    chunk.set(other.local(), game.registry.lookup("base:chest").unwrap());
    game.apply_remote_scene(at.chunk(), 1, chunk.clone(), []);
    assert!(!game.remote_vacuum_publication(1, None));
    assert!(!game.remote_vacuum_publication(2, Some(other)));
    assert!(!game.remote_vacuum_publication(2, Some(at)));
    // 两端场景都没有掉落，只有在线列表携带的发布号前进。
    assert!(game.remote_vacuum_publication(3, Some(at)));
    assert!(!game.remote_vacuum_publication(3, Some(at)));
    assert!(!game.remote_vacuum_publication(1, Some(at)));
    game.apply_remote_scene(
        at.chunk(),
        4,
        chunk.clone(),
        [drop_at(3, [1_500, 2_500, 3_500])],
    );
    assert!(game.apply_remote_scene_for_box(at.chunk(), 5, chunk.clone(), [], Some(at)));
    assert!(!game.remote_vacuum_publication(5, Some(at)));
    // 在线列表先于区块到达也只取一次。
    game.apply_remote_scene(
        at.chunk(),
        6,
        chunk.clone(),
        [drop_at(4, [1_500, 2_500, 3_500])],
    );
    assert!(game.remote_vacuum_publication(7, Some(at)));
    assert!(!game.apply_remote_scene_for_box(at.chunk(), 7, chunk, [], Some(at)));
}
