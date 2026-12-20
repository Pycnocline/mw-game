#![cfg(feature = "factory")]
//! 冶炼结构：控制器、炉膛节、外壳与能量口搭成后成形，生成炉子并从能量口取电。
//! 布局与数值按分片 README 手算（暂定布局）：升温每秒 100 度，一批 4000 毫秒，
//! 工位数 3 节 1 个、每多 2 节加 1 个。
#[allow(dead_code)]
mod common;
use common::{cfg, pump_pos, run};
use mw_play::VoxelGame;
use mw_runtime::RawCmd;
use mw_world::{BlockPos, BlockRegistry, AIR};

fn place(g: &mut VoxelGame, p: BlockPos, key: &str) {
    let id = g.registry().lookup(&format!("base:{key}")).unwrap();
    g.set_block(p, id).unwrap();
}

fn command(g: &VoxelGame, op: u64, p: BlockPos, verb: &str, params: &str) -> RawCmd {
    let target = if verb == "fuel" {
        "base:block_power"
    } else {
        "base:machine"
    };
    RawCmd {
        player: 1,
        op,
        expected_revision: g.production_revision(target).unwrap(),
        target: target.into(),
        payload: format!("{verb} {} {} {} {params}", p.x, p.y, p.z).into_bytes(),
    }
}

/// 在 `o` 处搭一座 `n` 节的冶炼结构，能量口外接电缆与发电机；返回控制器位置。
fn build(g: &mut VoxelGame, n: i32, controller: &str, port: &str) -> BlockPos {
    let o = origin_of(g);
    let at = |x, y, z| o.offset([x, y, z]);
    place(g, at(0, 0, 0), controller);
    for p in [at(0, 1, 0), at(0, -1, 0), at(0, 0, -1)] {
        place(g, p, "shell_t1");
    }
    place(g, at(0, 0, 1), port);
    for k in 1..=n {
        place(g, at(k, 0, 0), "smelter_chamber");
        for p in [at(k, 1, 0), at(k, -1, 0), at(k, 0, 1), at(k, 0, -1)] {
            place(g, p, "shell_t1");
        }
    }
    place(g, at(n + 1, 0, 0), "shell_t1");
    place(g, at(0, 0, 2), "cable");
    place(g, at(0, 0, 3), "generator");
    o
}

fn fire(g: &mut VoxelGame, o: BlockPos, bricks: u32, batches: u32, deg: u32) {
    let gen = o.offset([0, 0, 3]);
    for (op, p, verb, params) in [
        (1, gen, "fuel", "base:coal 64".to_string()),
        (2, o, "furnace_bricks", bricks.to_string()),
        (3, o, "furnace_order", format!("{batches} {deg}")),
    ] {
        let cmd = command(g, op, p, verb, &params);
        g.production_command(cmd).unwrap();
    }
}

fn origin_of(g: &VoxelGame) -> BlockPos {
    pump_pos(g).offset([1, 4, 0])
}

#[test]
fn a_formed_smelter_heats_from_its_energy_port_and_delivers_a_batch() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let o = build(&mut g, 3, "smelter_controller_t1", "port_energy_t1");
    g.frame(&Default::default(), 0.);
    let s = g.production_snapshot();
    assert_eq!((s.structures.formed, s.structures.tracked), (1, 1));
    assert_eq!(s.furnaces.len(), 1);
    assert_eq!(s.furnaces[0].blocked.as_deref(), Some("NoOrder"));
    fire(&mut g, o, 1, 1, 1000);
    // 每秒 100 度：2.5 秒后 250 度，没到配方温度，没有批次。
    g.frame(&Default::default(), 2.5);
    let w = g.production_snapshot();
    assert_eq!((w.furnaces[0].temp_deg, w.furnaces[0].running), (250, 0));
    assert!(w.furnaces[0].energy_used > 0);
    // 10 秒到 1000 度开第 1 批（耗 1 块砖），再 4 秒完成，共 14 秒。
    g.frame(&Default::default(), 11.4);
    let d = g.production_snapshot();
    assert_eq!(d.furnaces[0].delivered, 0);
    g.frame(&Default::default(), 0.2);
    let d = g.production_snapshot();
    assert_eq!((d.furnaces[0].delivered, d.furnaces[0].bricks), (1, 0));
}

#[test]
fn seven_chambers_run_three_batches_side_by_side() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let o = build(&mut g, 7, "smelter_controller_t1", "port_energy_t1");
    g.frame(&Default::default(), 0.);
    fire(&mut g, o, 1, 3, 1000);
    // 7 节三个工位：三批同时开工，同样在第 14 秒前后一起完成。
    g.frame(&Default::default(), 10.2);
    assert_eq!(g.production_snapshot().furnaces[0].running, 3);
    g.frame(&Default::default(), 4.0);
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 3);
}

#[test]
fn a_broken_smelter_stops_taking_orders_and_the_furnace_goes_with_the_controller() {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    run(&mut g, 300);
    let o = build(&mut g, 3, "smelter_controller_t2", "port_energy_t1");
    g.frame(&Default::default(), 0.);
    assert_eq!(g.production_snapshot().structures.formed, 1);
    // 少一格外壳就不成形，订单被拒绝。
    g.set_block(o.offset([2, 1, 0]), AIR);
    g.frame(&Default::default(), 0.);
    let s = g.production_snapshot();
    assert_eq!(s.structures.formed, 0);
    assert_eq!(s.furnaces[0].blocked.as_deref(), Some("unformed"));
    assert!(g
        .production_command(command(&g, 5, o, "furnace_order", "1 1000"))
        .is_err());
    // 补上又成形；拆掉控制器，炉子一起没有。
    place(&mut g, o.offset([2, 1, 0]), "shell_t3");
    g.frame(&Default::default(), 0.);
    assert_eq!(g.production_snapshot().structures.formed, 1);
    g.set_block(o, AIR);
    g.frame(&Default::default(), 0.);
    assert!(g.production_snapshot().furnaces.is_empty());
}

#[test]
fn slicing_game_time_differently_gives_the_same_furnace() {
    let state = |step: f32, frames: u32| {
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        run(&mut g, 300);
        let o = build(&mut g, 5, "smelter_controller_t1", "port_energy_t1");
        g.frame(&Default::default(), 0.);
        fire(&mut g, o, 1, 2, 1000);
        for _ in 0..frames {
            g.frame(&Default::default(), step);
        }
        let f = g.production_snapshot().furnaces[0].clone();
        (f.temp_deg, f.delivered, f.running, f.bricks, f.energy_used)
    };
    // 总共 15 秒游戏时间，按每帧 0.05 秒与每帧 0.25 秒推进，结果一致。
    assert_eq!(state(0.05, 300), state(0.25, 60));
}

#[test]
fn a_port_above_the_supply_tier_gets_no_heat_while_a_lower_port_does() {
    // 供电是一档发电机：二档能量口接不上一档电网，一档能量口可以（控制器取二者较低档）。
    let heat = |port: &str| {
        let mut g = VoxelGame::new(7, cfg()).unwrap();
        run(&mut g, 300);
        let o = build(&mut g, 3, "smelter_controller_t4", port);
        g.frame(&Default::default(), 0.);
        fire(&mut g, o, 1, 1, 1000);
        g.frame(&Default::default(), 2.0);
        g.production_snapshot().furnaces[0].temp_deg
    };
    assert_eq!(heat("port_energy_t1"), 200);
    assert_eq!(heat("port_energy_t2"), 0);
}

#[test]
fn heat_orders_and_bricks_survive_a_save_and_reload() {
    let path = std::env::temp_dir().join(format!("mw-smelter-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    let mut g = VoxelGame::open(Some(path.clone()), 7, cfg()).unwrap();
    run(&mut g, 300);
    let o = build(&mut g, 3, "smelter_controller_t1", "port_energy_t1");
    g.frame(&Default::default(), 0.);
    fire(&mut g, o, 1, 1, 1000);
    g.frame(&Default::default(), 5.0);
    let before = g.production_snapshot().furnaces[0].clone();
    assert_eq!(before.temp_deg, 500);
    g.save().unwrap();
    drop(g);
    let mut g = VoxelGame::open(Some(path.clone()), 7, cfg()).unwrap();
    for _ in 0..2000 {
        g.frame(&Default::default(), 0.);
        let ends = [[0, 0, 3], [4, 0, 0], [0, 1, 0], [0, -1, 0], [2, 0, -1]];
        if g.block(o).is_some() && ends.iter().all(|d| g.block(o.offset(*d)).is_some()) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    g.frame(&Default::default(), 0.);
    let loaded = g.production_snapshot();
    assert_eq!(loaded.structures.formed, 1);
    assert_eq!(loaded.furnaces[0].temp_deg, before.temp_deg);
    assert_eq!(loaded.furnaces[0].bricks, 1);
    // 再烧 9 秒：从 500 度共 14 秒，正好完成这一批。
    let cmd = command(&g, 9, o.offset([0, 0, 3]), "fuel", "base:coal 64");
    let _ = g.production_command(cmd);
    g.frame(&Default::default(), 9.1);
    assert_eq!(g.production_snapshot().furnaces[0].delivered, 1);
    let _ = std::fs::remove_dir_all(&path);
}
