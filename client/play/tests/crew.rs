//! 指挥台的工程单位：找到工程仓，下挖进仓、填方扣料、护住能用的方块。

use mw_command::Area;
use mw_crew::{Job, DEPOT_BLOCK};
use mw_items::PlayerInv;
use mw_play::{crew_api::CrewNotice, default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn world() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(None, 101, cfg).unwrap();
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g
}

fn run(g: &mut VoxelGame, s: &mut Survival<'_>) -> Vec<CrewNotice> {
    (0..600).filter_map(|_| g.crew_tick(100, s)).collect()
}

#[test]
fn drones_dig_into_the_depot_and_fill_from_it() {
    let mut g = world();
    let feet = g.player().body.pos;
    let post = [
        feet.x.floor() as i32 + 3,
        feet.y.floor() as i32 + 4,
        feet.z.floor() as i32,
    ];
    let [x, y, z] = post;
    let at = |dx: i32, dy: i32| BlockPos::new(x + dx, y + dy, z);
    let registry = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let (depot, stone, chest) = (
        registry(&g, DEPOT_BLOCK),
        registry(&g, "base:dirt"),
        registry(&g, "base:chest"),
    );
    for dx in -1..6 {
        for dy in -1..48 {
            g.set_block(at(dx, dy), AIR);
        }
    }
    g.set_block(at(0, 0), depot).unwrap();
    g.set_block(at(2, 0), stone).unwrap();
    g.set_block(at(3, 0), stone).unwrap();
    g.set_block(at(4, 0), chest).unwrap();
    assert_eq!(g.find_depot(post), Some([x, y, z]));

    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let row = Area::drag([x + 2, z], [x + 4, z]);
    // 整平到脚下那层：两块土挖掉，箱子能使用所以留着。
    assert_eq!(
        g.crew_order([x, y, z], &[(row, Job::Level(y - 1))], None),
        3
    );
    assert_eq!(g.block(at(2, 0)), Some(stone), "不是瞬间完成");
    run(&mut g, &mut s);
    assert_eq!(g.block(at(2, 0)), Some(AIR));
    assert_eq!(g.block(at(3, 0)), Some(AIR));
    assert_eq!(g.block(at(4, 0)), Some(chest));
    let stored = g.chest_at(at(0, 0)).unwrap();
    let dug = stored.read().unwrap().slots()[0].expect("挖出的泥土进仓");
    assert_eq!(dug.count, 2);

    // 仓里的泥土填回去，有几个填几个：三格的坑只能填两格。
    let floor = registry(&g, "base:stone");
    for dx in 1..4 {
        g.set_block(at(dx, -1), AIR);
        g.set_block(at(dx, -2), floor);
    }
    let pit = Area::drag([x + 1, z], [x + 3, z]);
    g.crew_order([x, y, z], &[(pit, Job::Level(y - 1))], Some(dug.item));
    let notices = run(&mut g, &mut s);
    let filled = (1..4)
        .filter(|&dx| g.block(at(dx, -1)) != Some(AIR))
        .count();
    assert_eq!(filled, 2, "{notices:?}");
    assert_eq!(stored.read().unwrap().count_of(dug.item.0), 0);
    assert!(notices.contains(&CrewNotice::Stalled(mw_crew::Stall::NoMaterial)));
}

#[test]
fn unfinished_orders_survive_a_reload() {
    let dir = std::env::temp_dir().join(format!("mw-crew-save-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cfg = || StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut g = VoxelGame::open(Some(dir.clone()), 101, cfg()).unwrap();
    for _ in 0..200 {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y, feet.z].map(|v| v.floor() as i32);
    let area = Area::drag([x + 2, z], [x + 4, z + 2]);
    let count = g.crew_order([x, y, z], &[(area, Job::Dig(2))], None);
    assert!(count > 0);
    g.save().unwrap();
    drop(g);

    let g = VoxelGame::open(Some(dir.clone()), 101, cfg()).unwrap();
    assert_eq!(g.crew_remaining(), count);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_ground_truck_drives_over_and_digs() {
    let mut g = world();
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x, feet.y + 6.0, feet.z].map(|v| v.floor() as i32);
    let registry = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let (depot, dirt) = (registry(&g, DEPOT_BLOCK), registry(&g, "base:dirt"));
    // 搭一块平台：下面一层实土，上面清空。
    for dx in -4..14 {
        for dz in -4..5 {
            for dy in 0..48 {
                let id = if dy == 0 { dirt } else { AIR };
                g.set_block(BlockPos::new(x + dx, y - 1 + dy, z + dz), id);
            }
        }
    }
    g.set_block(BlockPos::new(x, y, z), depot).unwrap();
    let area = Area::drag([x + 9, z - 1], [x + 11, z + 1]);
    for cx in 9..12 {
        for cz in -1..2 {
            g.set_block(BlockPos::new(x + cx, y, z + cz), dirt);
        }
    }
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    assert_eq!(g.crew_order([x, y, z], &[(area, Job::Dig(1))], None), 9);
    g.crew_tick(100, &mut s);
    let start = g.crew_trucks().map(|t| t.0).collect::<Vec<_>>();
    assert!(!start.is_empty(), "工程车停在地面上");
    let mut moved = false;
    for _ in 0..200 {
        g.crew_tick(100, &mut s);
        moved |= g
            .crew_trucks()
            .zip(&start)
            .any(|(t, a)| t.0.distance(*a) > 3.0);
    }
    assert!(moved, "工程车开过去干活");
    assert_eq!(g.crew_remaining(), 0);
    for cx in 9..12 {
        assert_eq!(g.block(BlockPos::new(x + cx, y, z)), Some(AIR));
    }
}

#[test]
fn a_far_site_stays_loaded_until_it_is_finished() {
    let mut g = world();
    let feet = g.player().body.pos;
    let [x, y, z] = [feet.x + 240., feet.y + 6.0, feet.z].map(|v| v.floor() as i32);
    let registry = |g: &VoxelGame, name: &str| g.registry().lookup(name).unwrap();
    let (depot, dirt) = (registry(&g, DEPOT_BLOCK), registry(&g, "base:dirt"));
    let target = BlockPos::new(x + 5, y, z);
    let frames = |g: &mut VoxelGame, s: &mut Survival<'_>, n: usize| {
        for _ in 0..n {
            g.frame(&FrameInput::default(), 0.016);
            g.crew_tick(50, s);
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    };
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Creative,
    };
    g.watch_at(Some(glam::Vec3::new(x as f32, y as f32, z as f32)));
    for _ in 0..2000 {
        frames(&mut g, &mut s, 1);
        // 工程仓和工地跨着两个区块，都载入了才能放。
        if g.block(BlockPos::new(x, y, z)).is_some() && g.block(target).is_some() {
            break;
        }
    }
    g.set_block(BlockPos::new(x, y, z), depot).unwrap();
    g.set_block(target, dirt).unwrap();
    let area = Area::drag([x + 5, z], [x + 5, z]);
    let top = |g: &VoxelGame| g.surface_below(x + 5, z, y + 10, 20);
    assert_eq!(top(&g), Some(y));

    // 关着开关走开：工地卸掉，活停在那里。
    g.set_keeps_sites(false);
    assert_eq!(g.crew_order([x, y, z], &[(area, Job::Dig(1))], None), 1);
    g.watch_at(None);
    frames(&mut g, &mut s, 100);
    assert_eq!(g.block(target), None, "远处区块应当已经卸载");
    assert_eq!(g.crew_remaining(), 1);

    g.set_keeps_sites(true);
    for _ in 0..3000 {
        frames(&mut g, &mut s, 1);
        if g.crew_remaining() == 0 {
            break;
        }
    }
    assert_eq!(g.crew_remaining(), 0, "人走开后工地没有继续施工");
    // 做完后不再占着内存。
    frames(&mut g, &mut s, 100);
    assert_eq!(g.held_site_chunks(), 0);
}
