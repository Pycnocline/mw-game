//! 成批读档与区块流入：结果和逐条处理相同，检查次数随结构数线性。

use mw_mod_structure::{kiln_blueprint_json, kiln_bricks, StructureModule, StructureSite};
use mw_mod_structure::{StructureSystem, KILN_BLOCKS};
use mw_runtime::System;
use mw_world::{coord, BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

fn system() -> StructureSystem {
    StructureModule::new(
        vec![kiln_blueprint_json()],
        KILN_BLOCKS.map(str::to_owned).to_vec(),
        vec![],
    )
    .create_system()
    .unwrap()
}

/// `n` 台窑沿 x 排开，每三台缺一块砖。
fn kilns(n: i32) -> Vec<(BlockPos, &'static str)> {
    let [ctrl, brick, port] = KILN_BLOCKS;
    let mut out = Vec::new();
    for i in 0..n {
        let at = BlockPos::new(coord(i * 7 - 20), 5, 0);
        out.extend([(at, ctrl), (at.offset([-1, 0, 0]), port)]);
        let missing = usize::from(i % 3 == 0);
        let bricks = kiln_bricks().into_iter().skip(missing);
        out.extend(bricks.map(|d| (at.offset(d), brick)));
    }
    out
}

#[test]
fn restoring_checks_each_structure_once_and_matches_block_by_block() {
    let n = 30;
    let mut stepped = system();
    for (p, name) in kilns(n) {
        let cmd = format!("place {} {} {} {name}", p.x, p.y, p.z);
        stepped.command(0, cmd.as_bytes()).unwrap();
    }
    let saved = stepped.save();
    let restored = system().restore(1, &saved).unwrap();
    let (a, b) = (stepped.snapshot(), restored.snapshot());
    assert_eq!((a.formed, a.tracked, a.blocks), (20, 30, b.blocks));
    assert_eq!((b.formed, b.tracked), (20, 30));
    assert_eq!(b.checks_run, 30, "读档时每个控制器只查一次");
    assert_eq!(restored.save(), saved);
}

#[test]
fn a_chunk_load_only_rechecks_structures_that_reach_into_it() {
    let mut reg = Registry::new();
    for name in KILN_BLOCKS {
        reg.register(BlockDef::solid(name, 0)).unwrap();
    }
    let mut world = World::new();
    for x in -3..15 {
        world.insert_chunk(ChunkPos::new(x, 0, 0), Chunk::filled(AIR));
        world.insert_chunk(ChunkPos::new(x, 0, -1), Chunk::filled(AIR));
    }
    for (p, name) in kilns(30) {
        world.set_block(p, reg.lookup(name).unwrap());
    }
    let mut site = StructureSite::new(&reg, &[&kiln_blueprint_json()]).unwrap();
    let events = world.drain_events();
    assert!(site.apply(&world, &events));
    let first = site.snapshot();
    assert_eq!((first.formed, first.tracked), (20, 30));

    // 同一区块再来一次：只重查碰得到它的几台，成形情况没变。
    let (checks, changes) = (site.checks_run(), site.changes());
    let chunk = mw_world::WorldEvent::ChunkLoaded(ChunkPos::new(5, 0, 0));
    assert!(!site.apply(&world, &[chunk]));
    let near = site.checks_run() - checks;
    assert!((1..=4).contains(&near), "重查了 {near} 台");
    assert_eq!(site.changes(), changes);

    // 拆掉控制器不触发检查，但算一次变化，整体模型靠它撤掉。

    let gone = BlockPos::new(-13, 5, 0);
    assert!(site.formed(gone));
    world.set_block(gone, AIR);
    let events = world.drain_events();
    assert!(site.apply(&world, &events));
    assert!(site.changes() > changes && !site.formed(gone));
    assert_eq!(site.snapshot().formed, 19);
}

#[test]
fn a_restored_world_matches_the_live_one_when_an_optional_cell_hangs_in_a_late_chunk() {
    // 烟囱落在 y=16 的区块，那里还没有方块；远处放一块砖才带出这个区块，砖的坐标排在窑前或窑后都一样。
    for far in ["15 31 15", "0 31 0"] {
        let mut live = system();
        let [ctrl, brick, port] = KILN_BLOCKS;
        let at = BlockPos::new(6, 13, 6);
        let mut cells = vec![(at, ctrl), (at.offset([-1, 0, 0]), port)];
        cells.extend(kiln_bricks().into_iter().map(|d| (at.offset(d), brick)));
        for (p, name) in cells {
            let cmd = format!("place {} {} {} {name}", p.x, p.y, p.z);
            live.command(0, cmd.as_bytes()).unwrap();
        }
        assert_eq!(live.snapshot().formed, 0, "烟囱所在区块还没有");
        live.command(0, format!("place {far} {brick}").as_bytes())
            .unwrap();
        assert_eq!(live.snapshot().formed, 1, "{far}");
        let restored = system().restore(1, &live.save()).unwrap();
        assert_eq!(restored.snapshot().formed, 1, "{far}");
    }
}
