//! 独立服务端新建的世界要和单机新建的世界认同一套方块和玩法包；
//! 单机加了新方块而服务端没跟上时，这里会列出缺了哪些。
#![cfg(all(feature = "factory", feature = "vault"))]

use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use std::collections::BTreeSet;

fn names(meta: &mw_save::WorldMeta) -> BTreeSet<String> {
    meta.names.names().iter().cloned().collect()
}

#[test]
fn server_world_knows_every_block_a_game_world_does() {
    let root = tempfile::tempdir().unwrap();
    let (game, server) = (root.path().join("game"), root.path().join("server"));
    drop(VoxelGame::open(Some(game.clone()), 7, StreamConfig::default()).unwrap());
    mw_network::authority::create_world(&server, 7).unwrap();
    let game = mw_save::read_world_meta(&game).unwrap();
    let server = mw_save::read_world_meta(&server).unwrap();
    let missing: Vec<_> = names(&game).difference(&names(&server)).cloned().collect();
    assert!(missing.is_empty(), "server world lacks {missing:?}");
    for key in ["packs.active", "profile", "overrides"] {
        assert_eq!(game.records.get(key), server.records.get(key), "{key}");
    }
    let active = mw_runtime::SavedPacks::decode_text(&game.records["packs.active"]).unwrap();
    assert_eq!(
        active.version_of("claims"),
        Some(mw_runtime::ENGINE_VERSION)
    );
    assert_eq!(
        active.version_of("waypoints"),
        Some(mw_runtime::ENGINE_VERSION)
    );
    let profile = mw_play::WorldProfile::decode(&game.records["profile"]).unwrap();
    assert!(profile.packs.contains("claims"));
    assert!(profile.packs.contains("waypoints"));
}
