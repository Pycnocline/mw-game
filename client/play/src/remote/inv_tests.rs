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
