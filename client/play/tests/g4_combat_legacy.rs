//! 旧单机战斗存档（`combat_state` v1）导入：生命、词缀、攻击时刻与刷怪计数无损进入 `mw-mod-combat`，
//! 之后保存只写新布局。旧字节按旧布局手工拼出，期望值不经任何编码器。

#![cfg(feature = "combat")]

use mw_mod_combat::CombatSystem;
use mw_play::{combat_pack, PackConfig, VoxelGame, COMBAT_STATE_DOMAIN, MOB_WANDERER_KIND};
use mw_player::FrameInput;
use mw_runtime::{Reader, Residency, StateStore, System, Writer};
use mw_stream::StreamConfig;

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn open(dir: &std::path::Path) -> VoxelGame {
    VoxelGame::open_with_packs(
        &Default::default(),
        Some(dir.to_path_buf()),
        404,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![combat_pack()]),
    )
    .unwrap()
}

fn run_frames(g: &mut VoxelGame, n: usize) {
    for _ in 0..n {
        g.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[test]
fn legacy_combat_state_imports_losslessly_and_resaves_in_the_new_layout() {
    let dir = std::env::temp_dir().join(format!("mw-play-combat-legacy-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (mob_id, orphan_id) = {
        let mut g = open(&dir);
        run_frames(&mut g, 180);
        let feet = g.player().body.pos;
        let pos = [
            ((feet.x + 20.0) * 1_000.0) as i32,
            (feet.y * 1_000.0) as i32,
            (feet.z * 1_000.0) as i32,
        ];
        let id = g
            .spawn_actor_kind(MOB_WANDERER_KIND, pos, Some(Residency::Persistent))
            .unwrap();
        g.save().unwrap();
        (id, id + 1_000)
    };

    // 旧布局：计数 7、时刻 35 000；一只带再生词缀（编号 3）的精英与一条没有生物的记录。
    let mut w = Writer::new();
    w.u32(1).u64(7).u64(35_000).u32(2);
    w.u64(mob_id)
        .u32(9)
        .u32(10)
        .u32(1)
        .u64(1_234)
        .u8(1)
        .u8(1)
        .u8(3);
    w.u64(orphan_id).u32(5).u32(10).u32(0).u64(0).u8(0);
    {
        let mut store = mw_save::DirStore::open(&dir, &mw_world::Registry::new()).unwrap();
        store.write_state(COMBAT_STATE_DOMAIN, &w.finish()).unwrap();
    }

    {
        let mut g = open(&dir);
        run_frames(&mut g, 120);
        g.save().unwrap();
    }
    let store = mw_save::DirStore::open(&dir, &mw_world::Registry::new()).unwrap();
    let bytes = store
        .read_state_checked(COMBAT_STATE_DOMAIN)
        .unwrap()
        .unwrap();
    let mut r = Reader::new(&bytes);
    assert_eq!(r.u32().unwrap(), 3, "保存后只剩新布局");
    let sys = CombatSystem::new(404)
        .unwrap()
        .restore(3, r.bytes().unwrap())
        .unwrap();
    let v = sys.view();
    assert_eq!((v.spawn_counter, v.last_spawn_ms), (7, 35_000));
    assert!(v.regen_on_hit);
    assert!(!v.enemies.contains_key(&orphan_id), "没有生物的记录被丢弃");
    let e = &v.enemies[&mob_id];
    assert_eq!(
        (e.fighter.hp, e.fighter.max_hp, e.fighter.regen_per_s),
        (9, 10, 1)
    );
    assert_eq!(e.last_attack_ms, 1_234);
    assert_eq!(e.kind, MOB_WANDERER_KIND);
    use mw_combat::Affix;
    assert_eq!(e.elite.as_ref().unwrap().affixes, vec![Affix::Regen]);
    let _ = std::fs::remove_dir_all(&dir);
}
