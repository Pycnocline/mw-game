//! 通过真实的代文件布局复核预写、恢复、修订冲突及分片隔离。

mod common;

use common::{player, World};
use mw_items::ItemRegistry;
use mw_player_store::{LocalPlayers, PlayerError, PlayerStore};
use mw_save::{ChunkStore, DirStore, StateStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::Registry;
use std::fs;

#[test]
fn both_players_recover_together_and_world_only_saves_inherit() {
    let dir = World::create("together");
    let reg = ItemRegistry::default();
    assert_eq!(dir.load(&reg, 7).unwrap(), None);
    assert!(!dir.0.join("players").exists());
    let mut world = dir.open();
    world.begin_batch();
    world.write_state("test", b"terrain-1").unwrap();
    LocalPlayers::open(&mut world, &reg)
        .unwrap()
        .stage(1, &[player(7, 1), player(9, 5)])
        .unwrap();
    assert!(matches!(
        LocalPlayers::open(&mut world, &reg),
        Err(PlayerError::WrongBatch)
    ));
    assert_eq!(dir.load(&reg, 7).unwrap(), None);
    world.flush().unwrap();
    assert_eq!(dir.load(&reg, 7).unwrap(), Some(player(7, 1)));
    assert_eq!(dir.load(&reg, 9).unwrap(), Some(player(9, 5)));
    // 离线玩家的原始代清单被回收后仍可按继承索引加载。
    for i in 2..6 {
        world.write_state("test", &[i]).unwrap();
    }
    assert!(!dir.0.join("save.2.manifest").exists());
    dir.save(&reg, &[player(7, 2)]).unwrap();
    assert_eq!(dir.load(&reg, 7).unwrap(), Some(player(7, 2)));
    assert_eq!(dir.load(&reg, 9).unwrap(), Some(player(9, 5)));
    assert_eq!(fs::read_dir(dir.0.join("players")).unwrap().count(), 3);
}

#[test]
fn abandoned_generation_never_becomes_visible_on_reuse() {
    let dir = World::create("orphan");
    let reg = ItemRegistry::default();
    dir.save(&reg, &[player(1, 1)]).unwrap();
    let mut world = dir.open();
    world.begin_batch();
    LocalPlayers::open(&mut world, &reg)
        .unwrap()
        .stage(2, &[player(1, 2), player(2, 1)])
        .unwrap();
    world.abort_batch();
    let mut branched = player(1, 2);
    branched.health = 3;
    dir.save(&reg, &[branched.clone()]).unwrap();
    assert_eq!(dir.open().generation(), Some(3));
    assert_eq!(dir.load(&reg, 1).unwrap(), Some(branched));
    assert_eq!(dir.load(&reg, 2).unwrap(), None);
}

#[test]
fn manifest_fallback_uses_paired_versions_and_skips_bad_generation() {
    let dir = World::create("fallback");
    let reg = ItemRegistry::default();
    for rev in 1..=2 {
        let mut world = dir.open();
        world.begin_batch();
        world.write_state("test", &[rev as u8]).unwrap();
        LocalPlayers::open(&mut world, &reg)
            .unwrap()
            .stage(rev, &[player(1, rev)])
            .unwrap();
        world.flush().unwrap();
    }
    fs::write(dir.0.join("save.3.manifest"), b"broken").unwrap();
    assert_eq!(dir.load(&reg, 1).unwrap(), Some(player(1, 1)));
    let mut world = dir.open();
    assert_eq!(world.read_state("test").unwrap(), Some(vec![1]));
    world.begin_batch();
    assert_eq!(world.batch_generation(), Some(4));
    LocalPlayers::open(&mut world, &reg)
        .unwrap()
        .stage(2, &[player(2, 1)])
        .unwrap();
    world.flush().unwrap();
    assert_eq!(dir.load(&reg, 1).unwrap(), Some(player(1, 1)));
    assert_eq!(dir.load(&reg, 2).unwrap(), Some(player(2, 1)));
    assert!(fs::read_dir(dir.0.join("players")).unwrap().any(|f| f
        .unwrap()
        .file_name()
        .to_string_lossy()
        .starts_with("p.2.4.")));
}

#[test]
fn a_damaged_or_missing_shard_is_not_a_new_player() {
    let dir = World::create("damaged");
    let reg = ItemRegistry::default();
    dir.save(&reg, &[player(1, 1), player(2, 1)]).unwrap();
    let shard = fs::read_dir(dir.0.join("players"))
        .unwrap()
        .map(|f| f.unwrap().path())
        .find(|f| f.file_name().unwrap().to_string_lossy().starts_with("p.1."))
        .unwrap();
    let mut bytes = fs::read(&shard).unwrap();
    bytes[20] ^= 1;
    fs::write(&shard, &bytes).unwrap();
    assert!(dir.load(&reg, 1).is_err());
    assert!(dir.save(&reg, &[player(1, 2)]).is_err());
    assert_eq!(fs::read(&shard).unwrap(), bytes);
    dir.save(&reg, &[player(2, 2)]).unwrap();
    fs::remove_file(&shard).unwrap();
    assert!(dir.load(&reg, 1).is_err());
    assert_eq!(dir.load(&reg, 2).unwrap(), Some(player(2, 2)));
    assert_eq!(dir.load(&reg, 3).unwrap(), None);
}

#[test]
fn idempotent_retry_and_conflicts_do_not_advance_the_world() {
    let dir = World::create("conflict");
    let reg = ItemRegistry::default();
    dir.save(&reg, &[player(1, 3)]).unwrap();
    dir.save(&reg, &[player(1, 3)]).unwrap();
    let mut different = player(1, 3);
    different.position[1] += 1.0;
    for states in [
        vec![player(1, 2)],
        vec![different],
        vec![player(1, 4), player(1, 4)],
    ] {
        assert!(matches!(
            dir.save(&reg, &states),
            Err(PlayerError::Conflict(PlayerId(1)))
        ));
    }
    assert_eq!(dir.open().generation(), Some(2));
    assert_eq!(dir.load(&reg, 1).unwrap(), Some(player(1, 3)));
}

#[test]
fn require_writable_generational_batch_and_current_world_base() {
    let dir = World::create("wrong-batch");
    let reg = ItemRegistry::default();
    let mut world = dir.open();
    assert!(matches!(
        LocalPlayers::open(&mut world, &reg)
            .unwrap()
            .stage(1, &[player(1, 1)]),
        Err(PlayerError::WrongBatch)
    ));
    world.begin_batch();
    assert!(matches!(
        LocalPlayers::open(&mut world, &reg)
            .unwrap()
            .stage(0, &[player(1, 1)]),
        Err(PlayerError::WrongBatch)
    ));
    let mut ro = DirStore::open_readonly(&dir.0, &Registry::new()).unwrap();
    ro.begin_batch();
    assert!(matches!(
        LocalPlayers::open(&mut ro, &reg)
            .unwrap()
            .stage(1, &[player(1, 1)]),
        Err(PlayerError::WrongBatch)
    ));
    assert!(!dir.0.join("players").exists());
    let mut legacy =
        DirStore::create_legacy(dir.0.join("legacy"), &Registry::new(), WorldMeta::default())
            .unwrap();
    assert!(matches!(
        LocalPlayers::open(&mut legacy, &reg),
        Err(PlayerError::WrongBatch)
    ));
}

#[test]
fn failed_world_manifest_write_does_not_publish_prepared_players() {
    let dir = World::create("manifest-write");
    let reg = ItemRegistry::default();
    dir.save(&reg, &[player(1, 1)]).unwrap();
    let mut world = dir.open();
    world.begin_batch();
    world.write_state("test", b"new").unwrap();
    LocalPlayers::open(&mut world, &reg)
        .unwrap()
        .stage(2, &[player(1, 2), player(2, 1)])
        .unwrap();
    // 在全部分片已落盘后，迫使清单临时文件创建失败。
    let blocker = dir.0.join("save.3.manifest.tmp");
    fs::create_dir(&blocker).unwrap();
    assert!(world.flush().is_err());
    world.abort_batch();
    fs::remove_dir(blocker).unwrap();
    assert_eq!(dir.open().read_state("test").unwrap(), None);
    assert_eq!(dir.load(&reg, 1).unwrap(), Some(player(1, 1)));
    assert_eq!(dir.load(&reg, 2).unwrap(), None);
    dir.save(&reg, &[player(1, 2), player(2, 1)]).unwrap();
    assert_eq!(dir.load(&reg, 2).unwrap(), Some(player(2, 1)));
}
