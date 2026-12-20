//! 床铺合成、夜间睡觉跳过黑夜、重生点持久化、毁床回退与饱腹补满验收测试。

use mw_items::{Grid, ItemStack, PlayerInv};
use mw_play::{Mode, PackConfig, Survival, TimeOfDay, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

static SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-bed-respawn-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn sandbox(dir: Option<PathBuf>, seed: i64) -> VoxelGame {
    VoxelGame::open_with_packs(
        &Default::default(),
        dir,
        seed,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap()
}

fn aim_at_block(g: &mut VoxelGame, s: &mut Survival<'_>) -> BlockPos {
    let look = FrameInput {
        mouse_delta: glam::Vec2::new(0., 4000.),
        ..FrameInput::default()
    };
    g.frame_with(&look, 0.016, s);
    for _ in 0..400 {
        let out = g.frame_with(&FrameInput::default(), 0.016, s);
        if let Some(h) = out.target {
            let p = BlockPos::new(h.cell.x, h.cell.y, h.cell.z);
            if g.block(p).is_some() {
                return p;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    panic!("没有瞄准到方块");
}

#[test]
fn bed_is_craftable_at_workbench_and_stacks_to_one() {
    let g = sandbox(None, 7);
    let bed = g.items().id("bed").unwrap();
    assert_eq!(g.items().max_stack(bed), 1);
    let mut grid = Grid::new(3, 3);
    let fiber = g.items().id("fiber").unwrap();
    let plank = g.items().id("plank").unwrap();
    for slot in [0, 1, 2] {
        grid.cells.set(slot, Some(ItemStack::new(fiber, 1)));
    }
    for slot in [3, 4, 5] {
        grid.cells.set(slot, Some(ItemStack::new(plank, 1)));
    }
    let crafted = grid.craft_once(g.recipes()).expect("床配方应可合成");
    assert_eq!((crafted.item, crafted.count), (bed, 1));
    assert!(g.registry().lookup("base:bed").is_some());
}

#[test]
fn right_click_bed_binds_in_daytime_and_sleeps_at_night_without_advancing_sim_clock() {
    let mut g = sandbox(None, 7);
    let (items, _) = mw_play::default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let at = aim_at_block(&mut g, &mut s);
    let stone = g.registry().lookup("base:stone").unwrap();
    let bed_id = g.registry().lookup("base:bed").unwrap();
    g.set_block(at.offset([0, -1, 0]), stone).unwrap();
    g.set_block(at, bed_id).unwrap();
    g.set_time_of_day(TimeOfDay::Noon);
    g.frame_with(&FrameInput::default(), 0.016, &mut s);
    let click = FrameInput {
        use_pressed: true,
        ..FrameInput::default()
    };
    let day_out = g.frame_with(&click, 0.016, &mut s);
    assert_eq!(g.respawn_bed(), Some(at));
    assert!(day_out.notices.iter().any(|n| n.contains("绑定床铺重生点")));

    g.set_time_of_day(TimeOfDay::Midnight);
    let sim_before = g.base_snapshot().now_ms;
    let night_out = g.frame_with(&click, 0.016, &mut s);
    assert!(night_out.notices.iter().any(|n| n.contains("已入睡至黎明")));
    assert_eq!(
        g.base_snapshot().now_ms,
        sim_before + 16,
        "睡觉不能推进权威模拟时钟"
    );
    assert!(
        g.environment_view().phase_ms < g.environment_view().day_length_ms / 2,
        "入睡后应推进至黎明"
    );
}

#[test]
fn bed_respawn_persists_across_reload_refills_hunger_and_falls_back_when_broken() {
    let dir = temp_dir("persist");
    let (bed_pos, world_spawn) = {
        let mut g = sandbox(Some(dir.clone()), 13);
        let world_spawn = g.respawn_point();
        let (items, _) = mw_play::default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let at = aim_at_block(&mut g, &mut s);
        let bed_id = g.registry().lookup("base:bed").unwrap();
        g.set_block(at, bed_id).unwrap();
        g.bind_bed_respawn(at);
        g.save().unwrap();
        (at, world_spawn)
    };
    let expected = glam::Vec3::new(
        bed_pos.x as f32 + 0.5,
        bed_pos.y as f32 + 1.0,
        bed_pos.z as f32 + 0.5,
    );
    let mut reopened = sandbox(Some(dir.clone()), 99);
    assert_eq!(reopened.respawn_bed(), Some(bed_pos));
    assert_eq!(reopened.respawn_point(), expected);
    // 确保床所在区块已加载。
    for _ in 0..300 {
        reopened.frame(&FrameInput::default(), 0.016);
        if reopened.block(bed_pos).is_some() {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    // 开启标准饮食强度并耗尽饱腹，验证重生补满饱腹且回到床上方。
    assert!(reopened.set_diet(mw_play::Intensity::Standard, true));
    let mut inv = PlayerInv::new();
    let (items, _) = mw_play::default_items().unwrap();
    inv.sync(&items);
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    reopened.restore_hunger("standard 0");
    assert_eq!(reopened.hunger_view().bar, 0);
    reopened.apply_damage(mw_play::DamageSource::Command, 100);
    reopened.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert!(reopened.vitals_view().dead);
    assert!(reopened.respawn());
    assert_eq!(reopened.hunger_view().bar, reopened.hunger_view().max);
    assert_eq!(reopened.respawn_point(), expected);

    // 破坏床铺后再次死亡重生：应回退至世界出生点并给出提示。
    reopened.set_block(bed_pos, AIR);
    reopened.apply_damage(mw_play::DamageSource::Command, 100);
    reopened.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert!(reopened.respawn());
    let out = reopened.frame_with(&FrameInput::default(), 0.016, &mut s);
    assert_eq!(reopened.respawn_bed(), None);
    assert_eq!(reopened.respawn_point(), world_spawn);
    assert!(
        out.notices.iter().any(|n| n.contains("床铺已损坏或移除")),
        "毁床后重生应给出提示：{:?}",
        out.notices
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn legacy_respawn_is_imported_once_then_world_records_win_even_after_clearing() {
    let dir = temp_dir("legacy");
    let world_spawn = sandbox(Some(dir.clone()), 7).respawn_point();
    {
        let mut store = mw_save::DirStore::open(&dir, &mw_world::Registry::new()).unwrap();
        store
            .update_meta(|m| {
                m.records.remove("respawn");
                m.records.insert("respawn_bed".into(), "-5 72 9".into());
            })
            .unwrap();
    }
    let vitals = dir.join("vitals.txt");
    std::fs::write(&vitals, "respawn -4.5 73 9.5\r\n8 1122").unwrap();
    let old = glam::Vec3::new(-4.5, 73.0, 9.5);
    {
        let mut game = sandbox(Some(dir.clone()), 8);
        assert_eq!(game.respawn_override(), Some(old));
        assert_eq!(game.respawn_bed(), None);
        game.save().unwrap();
    }
    let bed = BlockPos::new(8, 64, -7);
    {
        std::fs::write(&vitals, "respawn 3 4 5\n8 1122").unwrap();
        let mut game = sandbox(Some(dir.clone()), 9);
        assert_eq!(game.respawn_override(), Some(old));
        assert!(game.take_save_notices().iter().any(|n| matches!(
            n, mw_play::SaveNotice::ReadProblem(s) if s.contains("vitals.txt") && s.contains("records.respawn")
        )));
        game.bind_bed_respawn(bed);
        game.save().unwrap();
    }
    {
        let mut game = sandbox(Some(dir.clone()), 10);
        assert_eq!(
            game.respawn_override(),
            Some(glam::Vec3::new(8.5, 65.0, -6.5))
        );
        assert_eq!(game.respawn_bed(), Some(bed));
        game.set_respawn(None);
        game.save().unwrap();
    }
    {
        let mut game = sandbox(Some(dir.clone()), 11);
        assert_eq!(game.respawn_bed(), None);
        assert_eq!(game.respawn_override(), None);
        assert_eq!(game.respawn_point(), world_spawn);
        game.with_save_store(|s| {
            assert_eq!(s.meta().records["respawn"], "none");
            assert!(!s.meta().records.contains_key("respawn_bed"));
        })
        .unwrap();
    }
    std::fs::remove_dir_all(dir).unwrap();
}
