//! 砂床在单机里：要有篝火和料才开得了炉，铸成才扣料发货，没铸成一份不少，手艺和槽存得住。

use mw_items::{ItemStack, PlayerInv};
use mw_play::casting::rules::{Alloy, Stop};
use mw_play::casting::{CastingBlock, CastingEdit};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::path::PathBuf;

fn open(dir: Option<PathBuf>) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(dir, 2026, cfg).unwrap();
    for _ in 0..300 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    game
}

fn put(game: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = game.registry().lookup(name).unwrap();
    game.set_block(at, id).unwrap();
}

/// 能一锅浇满三件工具的槽。
fn carve(game: &mut VoxelGame, at: BlockPos) {
    let lines = [
        ((1, 8), (16, 8)),
        ((9, 5), (9, 7)),
        ((16, 5), (16, 7)),
        ((12, 9), (12, 10)),
    ];
    for ((x0, y0), (x1, y1)) in lines {
        for y in y0..=y1 {
            for x in x0..=x1 {
                game.edit_casting(at, CastingEdit::Dig((x, y), true));
            }
        }
    }
}

#[test]
fn a_full_pour_pays_once_and_a_bad_one_costs_nothing() {
    let dir = std::env::temp_dir().join(format!("mw-casting-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.sync(&items);
    let id = |k: &str| items.id(k).unwrap();
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let mut game = open(Some(dir.clone()));
    let p = game.player().body.pos;
    let at = BlockPos::new(p.x as i32 + 2, p.y as i32 + 2, p.z as i32);
    put(&mut game, at, "base:casting_bed");

    assert_eq!(
        game.pour_casting(at, &mut s),
        Err(CastingBlock::NoFire),
        "没有火"
    );
    put(&mut game, at.offset([1, 0, 0]), "base:campfire_tin");
    assert_eq!(game.pour_casting(at, &mut s), Err(CastingBlock::NoMetal));
    s.inv
        .inv
        .set(0, Some(ItemStack::new(id("copper_ingot"), 16)));
    s.inv.inv.set(1, Some(ItemStack::new(id("tin_ore"), 4)));

    let p = game.pour_casting(at, &mut s).unwrap();
    assert_eq!(p.flow.stop, Stop::Spread);
    assert!(!p.done(), "没挖槽");
    carve(&mut game, at);
    game.edit_casting(at, CastingEdit::Tin(3));
    assert_eq!(game.pour_casting(at, &mut s).unwrap().alloy, Alloy::Brittle);
    assert_eq!(s.inv.inv.count(id("copper_ingot")), 16, "回炉不扣料");
    assert!(!game.casting_learned(0));

    game.edit_casting(at, CastingEdit::Tin(1));
    assert!(game.pour_casting(at, &mut s).unwrap().done());
    assert_eq!(s.inv.inv.count(id("copper_ingot")), 8);
    assert_eq!(s.inv.inv.count(id("tin_ore")), 3);
    for tool in ["bronze_axe", "bronze_pick", "bronze_shovel"] {
        assert_eq!(s.inv.inv.count(id(tool)), 1, "{tool}");
    }

    // 拆掉重放是一张平的，手艺还在；存档重开后也一样。
    put(&mut game, at, "base:stone");
    game.frame(&FrameInput::default(), 0.05);
    put(&mut game, at, "base:casting_bed");
    assert_eq!(game.casting_bed(at).cut().count(), 0);
    assert!(game.edit_casting(at, CastingEdit::Recall));
    let kept = game.casting_bed(at);
    game.save().unwrap();
    drop(game);
    let mut game = open(Some(dir.clone()));
    assert_eq!(game.casting_bed(at), kept);
    assert!(game.casting_learned(0) && !game.casting_learned(1));
    assert!(game.pour_casting(at, &mut s).unwrap().done());
    assert_eq!(s.inv.inv.count(id("copper_ingot")), 0);

    // 锭模：八份铜出八块青铜锭，不用任何机器。
    s.inv
        .inv
        .set(0, Some(ItemStack::new(id("copper_ingot"), 8)));
    game.edit_casting(at, CastingEdit::Layout(2));
    for x in 1..=20 {
        game.edit_casting(at, CastingEdit::Dig((x, 8), true));
    }
    for x in [5, 10, 15, 20] {
        for y in [6, 7, 9, 10] {
            game.edit_casting(at, CastingEdit::Dig((x, y), true));
        }
    }
    game.edit_casting(at, CastingEdit::Tin(1));
    assert!(game.pour_casting(at, &mut s).unwrap().done());
    assert_eq!(s.inv.inv.count(id("ingot_bronze")), 8);
    drop(game);
    let _ = std::fs::remove_dir_all(&dir);
}
