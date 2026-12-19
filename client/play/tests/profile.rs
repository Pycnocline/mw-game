use mw_play::VoxelGame;
use mw_runtime::profile::{SimMode, WorldProfile};
use mw_scene::voxel::models::Models;
use mw_stream::StreamConfig;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..StreamConfig::default()
    }
}

fn dir(name: &str) -> std::path::PathBuf {
    let d = std::env::temp_dir().join(format!("mw-play-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

#[test]
fn world_profile_is_saved_and_wins_over_the_requested_one_on_reopen() {
    let d = dir("profile");
    {
        let g = VoxelGame::open_profile(
            &Models::default(),
            Some(d.clone()),
            2026,
            cfg(),
            WorldProfile::test(),
        )
        .unwrap();
        assert_eq!(g.profile.sim, SimMode::Test);
    }
    // 重开时请求稳定，仍以存档里的测试配置为准。
    let g = VoxelGame::open_profile(
        &Models::default(),
        Some(d.clone()),
        2026,
        cfg(),
        WorldProfile::stable(),
    )
    .unwrap();
    assert_eq!(g.profile, WorldProfile::test());
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn old_saves_without_a_profile_record_read_as_stable() {
    let d = dir("legacy");
    drop(VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap());
    let meta = d.join("world.txt");
    let text = std::fs::read_to_string(&meta).unwrap();
    let stripped: String = text
        .lines()
        .filter(|l| !l.starts_with("record profile "))
        .map(|l| format!("{l}\n"))
        .collect();
    assert_ne!(text, stripped, "新档应写入 profile 记录");
    std::fs::write(&meta, stripped).unwrap();
    let g = VoxelGame::open(Some(d.clone()), 7, cfg()).unwrap();
    assert_eq!(g.profile, WorldProfile::stable());
    let _ = std::fs::remove_dir_all(&d);
}
