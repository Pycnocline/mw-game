//! #937 玩家在异地读档后，远处已接单的工场应在地形流入前继续生产。
#![cfg(feature = "factory")]

use mw_machine::{Machine, MachineState};
use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, CHUNK_SIZE};
use std::path::Path;

const END: i32 = CHUNK_SIZE + 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Stay,
    Away,
    RestartAway,
}

#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    crusher: MachineState,
    fuel: u64,
    stored: u64,
    terminals: usize,
    machines: usize,
}

fn open(path: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..Default::default()
    };
    VoxelGame::open(Some(path.to_owned()), 937, cfg).unwrap()
}

fn check_residency(game: &VoxelGame, start: BlockPos, loaded: bool) {
    for dx in 0..=END {
        let pos = start.offset([dx, 0, 0]);
        assert_eq!(game.block(pos).is_some(), loaded, "工场方块 {pos:?}");
    }
}

/// 异步地形只消耗墙钟时间。异地读档时连过渡帧也不能加载工场。
fn settle(game: &mut VoxelGame, check: impl Fn(&VoxelGame)) {
    for _ in 0..2500 {
        game.frame(&Default::default(), 0.0);
        check(game);
        if !game.teleporting() && game.stream_is_idle() {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块流未就绪");
}

fn build(game: &mut VoxelGame) -> BlockPos {
    let feet = game.player().body.pos.floor().as_ivec3();
    let origin = BlockPos::new(feet.x, feet.y, feet.z).chunk().origin();
    // 发电机、十六格电缆和破碎机分别在连续三个区块中。
    let start = BlockPos::new(origin.x - 1, feet.y + 2, feet.z + 1);
    for dx in 0..=END {
        let name = match dx {
            0 => "base:generator",
            END => "base:crusher",
            _ => "base:cable",
        };
        let block = game.registry().lookup(name).unwrap();
        game.set_block(start.offset([dx, 0, 0]), block).unwrap();
    }
    game.frame(&Default::default(), 0.0);
    let host = game.industry().unwrap();
    assert_eq!(host.add_fuel(start, "coal", 1), 1);
    let ore = host.items().id("copper_ore").unwrap().0;
    let inserted = host.with_machine(start.offset([END, 0, 0]), |m| m.input.insert(ore, 6));
    assert_eq!(inserted, Some(6));
    start
}

fn snapshot(game: &mut VoxelGame, start: BlockPos, now: u64) -> Snapshot {
    assert_eq!(game.base_snapshot().now_ms, now);
    assert_eq!(game.actor_sim_ms(), now);
    assert_eq!(game.environment_view().sim_ms, now);
    let production = game.production_snapshot();
    assert_eq!(production.now_ms, now);
    let host = game.industry().unwrap();
    assert_eq!(host.now_ms(), now);
    let crusher = host
        .read_machine(start.offset([END, 0, 0]), Machine::capture)
        .expect("地形未流入时也应能读取已接单机器");
    Snapshot {
        crusher,
        fuel: production.fuel,
        stored: production.stored,
        terminals: production.power_terminals,
        machines: production.machines,
    }
}

fn restart(
    mut game: VoxelGame,
    path: &Path,
    start: BlockPos,
    now: u64,
    saved: &Snapshot,
) -> VoxelGame {
    check_residency(&game, start, false);
    game.save().unwrap();
    game.save().unwrap();
    drop(game);
    let mut restored = open(path);
    check_residency(&restored, start, false);
    settle(&mut restored, |g| check_residency(g, start, false));
    assert_eq!(&snapshot(&mut restored, start, now), saved, "同刻重复存读");
    restored
}

fn advance(game: &mut VoxelGame, start: BlockPos, loaded: bool, seconds: usize) {
    // 保持传送高度，避免两地地表高差影响垂直方向的区块驻留。
    game.allow_flight(true);
    assert!(game.set_flying(true));
    // 125 毫秒能用帧时长精确表示，排除浮点余数对检查点的影响。
    for _ in 0..seconds * 8 {
        game.frame(&Default::default(), 0.125);
        check_residency(game, start, loaded);
    }
}

fn run(route: Route) -> [Snapshot; 3] {
    let path = std::env::temp_dir().join(format!("mw-grid-cold-{}-{route:?}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut game = open(&path);
    settle(&mut game, |_| {});
    let spawn = game.player().body.pos;
    game.teleport(spawn + glam::DVec3::X * 512.0);
    settle(&mut game, |_| {});
    let workshop = game.player().body.pos;
    let start = build(&mut game);
    advance(&mut game, start, true, 2);
    let first = snapshot(&mut game, start, 2_000);
    let loaded = route == Route::Stay;
    if !loaded {
        game.teleport(spawn);
        settle(&mut game, |_| {});
        check_residency(&game, start, false);
        assert_eq!(snapshot(&mut game, start, 2_000), first);
    }
    if route == Route::RestartAway {
        game = restart(game, &path, start, 2_000, &first);
    }

    // 第一批交付、第二批过半后，在没有加载过工场地形的会话里再次保存。
    advance(&mut game, start, loaded, 4);
    let second = snapshot(&mut game, start, 6_000);
    if route == Route::RestartAway {
        game = restart(game, &path, start, 6_000, &second);
    }
    advance(&mut game, start, loaded, 10);
    let finished = snapshot(&mut game, start, 16_000);
    if !loaded {
        game.teleport(workshop);
        settle(&mut game, |_| {});
        check_residency(&game, start, true);
        assert_eq!(
            game.block(start.offset([END, 0, 0])),
            game.registry().lookup("base:crusher")
        );
        assert_eq!(
            snapshot(&mut game, start, 16_000),
            finished,
            "返回时重复生产"
        );
    }
    drop(game);
    std::fs::remove_dir_all(path).unwrap();
    [first, second, finished]
}

#[test]
fn remote_restart_preserves_order_progress_before_terrain_arrives() {
    let reference = run(Route::Stay);
    // 每批 2 矿制 3 粉，持续 4 秒，每毫秒耗能 20。分别核对库存、在制和交付。
    for (i, state) in reference.iter().enumerate() {
        let m = &state.crusher;
        let (started, delivered, energy) = [(1, 0, 40_000), (2, 3, 120_000), (3, 9, 240_000)][i];
        assert_eq!(m.next_seq, started);
        assert_eq!(m.energy_used, energy);
        assert_eq!(
            m.input.iter().map(|s| s.count).sum::<u32>(),
            6 - 2 * started as u32
        );
        assert_eq!(m.output.iter().map(|s| s.count).sum::<u32>(), delivered);
        let reserved = m.output.iter().map(|s| s.reserved).sum::<u32>();
        if i < 2 {
            assert_eq!(m.order.as_ref().unwrap().remaining, 3 - started);
            assert_eq!(m.batches.len(), 1);
            assert_eq!(m.batches[0].progress_ms, 2_000);
            assert_eq!(reserved, 3);
        } else {
            assert!(m.batches.is_empty());
            assert_eq!(reserved, 0);
        }
    }
    assert_eq!(run(Route::Away), reference);
    assert_eq!(run(Route::RestartAway), reference);
}

#[test]
fn old_and_stale_indexes_fall_back_without_synthesizing_removed_devices() {
    use mw_save::paged::{read_paged, write_paged};
    use mw_save::{ChunkStore, DirStore, StateStore};
    let path = std::env::temp_dir().join(format!("mw-grid-index-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut game = open(&path);
    settle(&mut game, |_| {});
    let start = build(&mut game);
    let pos = start.offset([END, 0, 0]);
    advance(&mut game, start, true, 2);
    game.save().unwrap();
    advance(&mut game, start, true, 2);
    let original = snapshot(&mut game, start, 4_000);
    game.save().unwrap();
    // 设备没增没减，再存一次只重写记着时刻的目录。
    let sites = mw_save::inspect::inspect(&path).unwrap().parts["factory_sites"];
    assert!(sites.files > 1);
    assert_eq!(sites.written_files, 1);
    drop(game);

    let reg = mw_world::Registry::new();
    let mut store = DirStore::open(&path, &reg).unwrap();
    let bytes = store.read_state("factory_sites").unwrap().unwrap();
    let saved = read_paged(&mut store, "factory_sites", &bytes).unwrap();
    // 根里是版本 1 字节和时刻 8 字节。
    let mut root = saved.root.clone();
    assert_eq!(root.len(), 9);
    store.remove_state("factory_sites").unwrap();
    store.flush().unwrap();
    drop(store);
    let mut old = open(&path);
    assert!(!old.industry().unwrap().is_machine(pos));
    settle(&mut old, |_| {});
    assert_eq!(snapshot(&mut old, start, 4_000), original);
    drop(old);

    // 用给定的根和最初那份位置重写索引，返回目录字节。
    let write = |root: &[u8]| {
        let mut store = DirStore::open(&path, &reg).unwrap();
        let revs: Vec<_> = saved.pages.iter().map(|p| (p.0, p.1)).collect();
        let mut page = |key| saved.pages.iter().find(|p| p.0 == key).unwrap().2.clone();
        let written = write_paged(
            &mut store,
            "factory_sites",
            root,
            &revs,
            &mut Default::default(),
            &mut page,
        );
        store.flush().unwrap();
        written.unwrap().directory
    };
    root[1..9].copy_from_slice(&3_999u64.to_le_bytes());
    write(&root);
    let mut stale = open(&path);
    assert!(!stale.industry().unwrap().is_machine(pos));
    settle(&mut stale, |_| {});
    assert_eq!(snapshot(&mut stale, start, 4_000), original);

    // 工场索引来自上一回有效保存。即使时钟相同，清单中的真实方块仍应优先。
    stale.set_block(pos, mw_world::AIR).unwrap();
    stale.frame(&Default::default(), 0.0);
    stale.save().unwrap();
    drop(stale);
    root[1..9].copy_from_slice(&4_000u64.to_le_bytes());
    write(&root);
    let mut removed = open(&path);
    assert!(!removed.industry().unwrap().is_machine(pos));
    settle(&mut removed, |_| {});
    assert_eq!(removed.block(pos), Some(mw_world::AIR));
    assert!(!removed.industry().unwrap().is_machine(pos));
    drop(removed);

    root[0] += 1;
    let bytes = write(&root);
    assert!(VoxelGame::open(Some(path.clone()), 937, StreamConfig::default()).is_err());
    assert_eq!(
        DirStore::open_readonly(&path, &reg)
            .unwrap()
            .read_state_checked("factory_sites")
            .unwrap(),
        Some(bytes)
    );
    std::fs::remove_dir_all(path).unwrap();
}
