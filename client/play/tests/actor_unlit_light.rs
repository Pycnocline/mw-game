//! 区块光照还没算完时，露天的生物不能画成纯黑。

use mw_play::VoxelGame;
use mw_scene::voxel::{actors::ActorRenderInstance, models::Models};
use mw_stream::StreamConfig;

#[test]
fn actor_in_the_open_is_lit_before_chunk_light_is_ready() {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let game = VoxelGame::open_with(&Models::default(), None, 7, cfg).unwrap();
    // 刚开档还没跑过任何一帧，高空这一格一定没有算好的光照。
    let draws = game.actor_draws(&[ActorRenderInstance {
        id: 1,
        kind_name: "base:mob_wanderer".into(),
        pos: [0.5, 200.0, 0.5],
        yaw: 0.0,
        half_width: 0.35,
        height: 1.8,
    }]);
    assert_eq!(draws[0].sky_light, 255);
    assert_eq!(draws[0].block_light, 0);
}
