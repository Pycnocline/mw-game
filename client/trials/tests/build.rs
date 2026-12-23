//! 每个场景都现搭一遍并重新打开，搭不出来就在这里失败。

use mw_play::VoxelGame;
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use mw_worldgen::FLAT_SURFACE;

/// 存盘后应当还在的标志方块：场景、相对地面的坐标、方块名。
const LANDMARKS: &[(&str, [i32; 3], &str)] = &[
    ("monitor", [8, 4, -7], "base:camera_probe:east"),
    ("monitor", [-2, 1, -6], "base:monitor_screen:south"),
    ("vehicles", [-50, 0, -32], "base:water"),
    ("vehicles", [23, 3, -43], "base:dock_in:west"),
    ("blast", [0, 1, -18], "base:tnt"),
    ("blast_1k", [0, 1, -55], "base:tnt"),
    ("blast_10k", [0, 1, -70], "base:tnt"),
    ("blast_50k", [0, 1, -90], "base:tnt"),
    ("console", [0, 1, -3], "base:command_post"),
    ("storage", [-7, 1, -6], "base:vault_wireless_point"),
    ("sky_towers", [-52, 1, 0], "base:lift_pad"),
    ("sky_towers", [-52, 273, 0], "base:lift_pad"),
    ("voyage", [0, 1, -7], "base:voyage_console"),
    ("ritual", [0, 1, -10], "base:ritual_altar"),
    ("infusion", [1, 1, -6], "base:infusion_arm_t1"),
    ("alum", [882, 1, 101], "base:plant_terminal_alum"),
    ("catalyst", [0, 3, -5], "base:catalyst_forge_controller"),
    ("refinery", [662, 1, 171], "base:plant_terminal_refinery"),
    ("car_campus", [151, 1, -93], "base:plant_terminal_car"),
    ("ship_campus", [-37, 1, -13], "base:plant_terminal_ship"),
    ("port", [0, 1, -19], "base:dock_office_t4:south"),
    ("water", [-7, 1, -13], "base:plant_terminal_water"),
    ("solar", [-7, 1, -13], "base:plant_terminal_solar"),
    ("forge", [0, 112, -50], "base:star_forge_core_controller"),
    ("steam", [-6, 1, -12], "base:boiler_brick_controller_t2"),
    ("steam", [-8, 1, -9], "base:water_pump_t0"),
];

#[test]
fn every_trial_builds_and_reopens() {
    let root = std::env::temp_dir().join(format!("mw-trials-{}", std::process::id()));
    for trial in mw_trials::all() {
        let dir = root.join(trial.id);
        let start = std::time::Instant::now();
        mw_trials::build(trial.id, &dir).unwrap_or_else(|e| panic!("{}: {e}", trial.id));
        eprintln!("{} {:.1}s", trial.id, start.elapsed().as_secs_f32());
        let cfg = StreamConfig {
            radius_h: 1,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let mut game = VoxelGame::open_with(&Models::default(), Some(dir), 1, cfg).unwrap();
        for (_, [x, y, z], name) in LANDMARKS.iter().filter(|l| l.0 == trial.id) {
            let at = BlockPos::new(*x, FLAT_SURFACE as i32 + y, *z);
            mw_showcase::ctx::goto(&mut game, at).unwrap();
            let block = game.block(at).and_then(|b| game.registry().def(b));
            let found = block.map(|d| d.name.clone());
            assert_eq!(found.as_deref(), Some(*name), "{}", trial.id);
        }
    }
    assert!(mw_trials::build("nowhere", &root.join("x")).is_err());
    std::fs::remove_dir_all(&root).unwrap();
}
