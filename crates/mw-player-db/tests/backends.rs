//! 文件与数据库两种后端喂同样的玩家快照，结果一致；错库、缺库、混用后端都拒绝。

use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_player_db::{PlayerDb, FILE};
use mw_player_store::{BlobPlayers, LocalPlayers, Mode, PlayerState, PlayerStore, MAIN_DIMENSION};
use mw_save::{ChunkStore, DirStore, WorldMeta};
use mw_session::PlayerId;
use mw_world::{BlockDef, BlockId, BlockRegistry};
use std::path::{Path, PathBuf};

struct NoBlocks;
impl BlockRegistry for NoBlocks {
    fn len(&self) -> usize {
        0
    }
    fn def(&self, _: BlockId) -> Option<&BlockDef> {
        None
    }
    fn lookup(&self, _: &str) -> Option<BlockId> {
        None
    }
}

fn items() -> ItemRegistry {
    ItemRegistry::from_json(
        r#"{"items":[{"key":"base:stone","name":"石头","category":"block","stack":64}]}"#,
    )
    .unwrap()
}

fn player(items: &ItemRegistry, id: u64, revision: u64, count: u32) -> PlayerState {
    let mut survival = PlayerInv::new();
    let stone = items.id("base:stone").unwrap();
    assert_eq!(survival.give(items, ItemStack::new(stone, count)), None);
    PlayerState {
        player: PlayerId(id),
        revision,
        position: [1.0, 2.0, 3.0],
        yaw: 0.5,
        pitch: 0.0,
        respawn: None,
        mode: Mode::Survival,
        survival,
        creative: PlayerInv::new(),
        health: 7,
        air_ms: 30,
        diet: vec![1, 2],
        dimension: MAIN_DIMENSION.into(),
        at: Vec::new(),
        progress: mw_items::PlayerProgress::default(),
    }
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-player-db-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    DirStore::create(&dir, &NoBlocks, WorldMeta::default()).unwrap();
    dir
}

fn open(dir: &Path) -> DirStore {
    DirStore::open(dir, &NoBlocks).unwrap()
}

/// 预写一批玩家；`publish` 为假时模拟提交前中断。
fn save(dir: &Path, items: &ItemRegistry, states: &[PlayerState], database: bool, publish: bool) {
    let mut world = open(dir);
    let base = world.generation().unwrap();
    world.begin_batch();
    if database {
        let mut db = PlayerDb::open(&mut world).unwrap();
        let store = BlobPlayers::open(&mut world, items, &mut db).unwrap();
        store.stage(base, states).unwrap();
    } else {
        let store = LocalPlayers::open(&mut world, items).unwrap();
        store.stage(base, states).unwrap();
    }
    if publish {
        world.flush().unwrap();
    }
}

fn load(dir: &Path, items: &ItemRegistry, id: u64, database: bool) -> Option<PlayerState> {
    let mut world = open(dir);
    let id = PlayerId(id);
    if database {
        let mut db = PlayerDb::open(&mut world).unwrap();
        let store = BlobPlayers::open(&mut world, items, &mut db).unwrap();
        store.load(id).unwrap()
    } else {
        let store = LocalPlayers::open(&mut world, items).unwrap();
        store.load(id).unwrap()
    }
}

#[test]
fn both_backends_return_the_last_published_snapshot() {
    let items = items();
    for database in [false, true] {
        let dir = temp(if database { "db" } else { "files" });
        let first = [player(&items, 1, 1, 10), player(&items, 2, 1, 5)];
        save(&dir, &items, &first, database, true);
        // 中断的批次写进了后端，但索引没有发布。
        save(&dir, &items, &[player(&items, 1, 2, 64)], database, false);
        assert_eq!(load(&dir, &items, 1, database), Some(first[0].clone()));
        // 代号重用、同号换内容：之前的孤立记录不挡路，也不会被读到。
        let second = player(&items, 1, 2, 32);
        save(&dir, &items, std::slice::from_ref(&second), database, true);
        assert_eq!(load(&dir, &items, 1, database), Some(second));
        assert_eq!(load(&dir, &items, 2, database), Some(first[1].clone()));
        assert_eq!(load(&dir, &items, 3, database), None);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[test]
fn missing_foreign_or_mixed_backends_are_refused() {
    let items = items();
    let (own, other) = (temp("own"), temp("other"));
    for dir in [&own, &other] {
        save(dir, &items, &[player(&items, 1, 1, 1)], true, true);
    }
    // 绑定了数据库的世界不能再走文件后端。
    assert!(LocalPlayers::open(&mut open(&own), &items).is_err());
    // 别的世界的库。
    std::fs::copy(other.join(FILE), own.join(FILE)).unwrap();
    assert!(PlayerDb::open(&mut open(&own)).is_err());
    std::fs::remove_file(own.join(FILE)).unwrap();
    assert!(PlayerDb::open(&mut open(&own)).is_err());
    assert!(!own.join(FILE).exists(), "缺库不能悄悄新建");
    // 文件后端的旧世界不能直接换库。
    let old = temp("old");
    save(&old, &items, &[player(&items, 1, 1, 1)], false, true);
    let mut world = open(&old);
    world.begin_batch();
    assert!(PlayerDb::open(&mut world).is_err());
    for dir in [own, other, old] {
        let _ = std::fs::remove_dir_all(dir);
    }
}
