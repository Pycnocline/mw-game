//! 大环上的掉落物落地后会被摩擦停住，不会越滑越快 (#2948)。
mod kit;
use kit::open_seeded as open;
use mw_items::{ItemStack, PlayerInv};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_play::{default_items, Mode, RingPlan, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_world::{BlockPos, BlockRegistry, AIR};

const DT: f32 = 1.0 / 60.0;

fn run(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, frames: u32) {
    for _ in 0..frames {
        game.frame_with(input, DT, s);
    }
}

fn setup_legacy_ring(
    tag: &str,
) -> (
    std::path::PathBuf,
    VoxelGame,
    mw_space_store::SpaceKey,
    mw_items::ItemRegistry,
    PlayerInv,
) {
    let dir = std::env::temp_dir().join(format!("mw-ring-drop-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    // 填满背包，确保挖下来的掉落物留在甲板上不被拾取。
    let stone = items.id("stone").unwrap();
    for slot in 0..inv.inv.slots().len() {
        inv.inv.set(slot, Some(ItemStack::new(stone, 64)));
    }
    let mut game = open(&dir);
    let dirt = game.registry().lookup("base:dirt").unwrap();
    let rock = game.registry().lookup("base:stone").unwrap();
    let plan = RingPlan {
        center: [0.5, 400.0, 0.5],
        heading: 0.0,
        lap_seconds: 15.0,
        skin: [dirt, dirt, rock],
    };
    let key = game.spawn_legacy_ring(&plan).unwrap();
    game.set_ring_vacuum(key, true).unwrap();
    (dir, game, key, items, inv)
}

#[test]
fn ring_drop_comes_to_rest_after_digging_and_leaving_attract_range() {
    let (dir, mut game, key, items, mut inv) = setup_legacy_ring("dig");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let idle = FrameInput::default();
    let dirt = game.registry().lookup("base:dirt").unwrap();

    game.return_to_ring_entrance(key).unwrap();
    run(&mut game, &mut s, &idle, 60);
    let (on, feet) = game.on_space().expect("应位于大环内甲板");
    assert_eq!(on, key);

    let below = BlockPos::new(feet.x.floor() as i32, -1, feet.z.floor() as i32);
    assert_eq!(game.space_block(key, below), Some(dirt));
    let down = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 1e5),
        ..idle
    };
    run(&mut game, &mut s, &down, 1);
    let dig = FrameInput {
        attack_held: true,
        ..idle
    };
    for _ in 0..600 {
        run(&mut game, &mut s, &dig, 1);
        if game.space_block(key, below) == Some(AIR) {
            break;
        }
    }
    assert_eq!(game.space_block(key, below), Some(AIR));

    // 跳出刚挖的坑并走开超过吸附半径（1.8 格），避免满背包时仍被近身吸附干扰落点。
    let jump_forward = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            jump: true,
            ..MoveInput::default()
        },
        ..idle
    };
    run(&mut game, &mut s, &jump_forward, 30);
    let forward = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..idle
    };
    run(&mut game, &mut s, &forward, 90);
    let (_, after_walk) = game.on_space().unwrap();
    eprintln!("player feet after stepping away: {after_walk:?}");

    // 等待掉落物落地稳定后开始逐秒采样。
    let mut samples = Vec::new();
    for sec in 0..=15u32 {
        if sec > 0 {
            run(&mut game, &mut s, &idle, 60);
        }
        let list: Vec<_> = game.loose_items().collect();
        assert_eq!(list.len(), 1, "sec={sec}: 应有 1 个掉落物");
        let d = list[0];
        samples.push((sec, d.pos, d.vel));
        eprintln!(
            "dig  sec={sec:2} pos=({:.4}, {:.4}, {:.4}) vel=({:.4}, {:.4}, {:.4})",
            d.pos[0], d.pos[1], d.pos[2], d.vel[0], d.vel[1], d.vel[2]
        );
    }

    let p0 = samples[0].1;
    let p2 = samples[2].1;
    let p15 = samples[15].1;
    let v2 = samples[2].2;
    let dist_2_to_15 = (p15[0] - p2[0]).hypot(p15[2] - p2[2]);
    let dist_0_to_15 = (p15[0] - p0[0]).hypot(p15[2] - p0[2]);
    // 落地后 y 应在洞底 (-0.875) 或甲板顶面 (0.125) 贴地。
    for &(sec, p, _) in &samples[1..] {
        let on_deck = (p[1] - 0.125).abs() < 0.05;
        let on_pit = (p[1] + 0.875).abs() < 0.05;
        assert!(on_deck || on_pit, "sec={sec}: y={} 未贴地", p[1]);
    }
    assert!(
        v2[0].abs() < 1e-2 && v2[2].abs() < 1e-2,
        "dig 落地 2s 后速度未归零: vel={v2:?}"
    );
    assert!(
        dist_2_to_15 < 0.01,
        "dig 落地 2s 后仍在滑行: dist={dist_2_to_15:.4}, p2={p2:?}, p15={p15:?}"
    );
    assert!(
        dist_0_to_15 <= 2.0,
        "dig 15s 内累计位移过大: dist={dist_0_to_15:.4}, p0={p0:?}, p15={p15:?}"
    );

    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn ring_drop_on_intact_deck_stops_sliding() {
    let (dir, mut game, key, items, mut inv) = setup_legacy_ring("deck");
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let idle = FrameInput::default();
    let loc = DropLocation::in_space(DEFAULT_DIM, key.0);
    let dirt = items.id("dirt").unwrap();
    // 放到内甲板上方（无坑），模拟挖掘散射后落在甲板上。
    game.drop_item_in(
        loc.clone(),
        [0.5, 0.5, 10.5],
        ItemStack::new(dirt, 1),
        64,
        30.0,
    );

    let mut samples = Vec::new();
    for sec in 0..=15u32 {
        if sec > 0 {
            run(&mut game, &mut s, &idle, 60);
        }
        let list: Vec<_> = game.loose_items_in(&loc).collect();
        assert_eq!(list.len(), 1, "sec={sec}: 应有 1 个掉落物");
        let d = list[0];
        samples.push((sec, d.pos, d.vel));
        eprintln!(
            "deck sec={sec:2} pos=({:.4}, {:.4}, {:.4}) vel=({:.4}, {:.4}, {:.4})",
            d.pos[0], d.pos[1], d.pos[2], d.vel[0], d.vel[1], d.vel[2]
        );
    }

    let p0 = samples[0].1;
    let p2 = samples[2].1;
    let v2 = samples[2].2;
    let p15 = samples[15].1;
    let dist_2_to_15 = (p15[0] - p2[0]).hypot(p15[2] - p2[2]);
    let dist_0_to_15 = (p15[0] - p0[0]).hypot(p15[2] - p0[2]);
    for &(sec, p, _) in &samples[1..] {
        assert!((p[1] - 0.125).abs() < 0.05, "sec={sec}: y={} 未贴地", p[1]);
    }
    assert!(
        v2[0].abs() < 1e-2 && v2[2].abs() < 1e-2,
        "deck 落地 2s 后速度未归零: vel={v2:?}"
    );
    assert!(
        dist_2_to_15 < 0.01,
        "deck 落地 2s 后仍在滑行: dist={dist_2_to_15:.4}, p2={p2:?}, p15={p15:?}"
    );
    assert!(
        dist_0_to_15 <= 2.0,
        "deck 15s 内累计位移过大: dist={dist_0_to_15:.4}, p0={p0:?}, p15={p15:?}"
    );

    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
