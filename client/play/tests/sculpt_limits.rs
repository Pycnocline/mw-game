//! 雕琢工具（`mw-sculpt`）在 `mw-play` 中的上限校验、中英文提示一致性与剪贴板状态方块保护测试。

#[allow(dead_code)]
mod common;

use common::cfg;
use mw_play::{SculptBrushRequest, SculptRequest, VoxelGame};
use mw_player::FrameInput;
use mw_sculpt::MAX_SMOOTH_ITERATIONS;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

fn settled_game() -> VoxelGame {
    let mut g = VoxelGame::new(7, cfg()).unwrap();
    let deadline = Instant::now() + Duration::from_secs(60);
    while Instant::now() < deadline && (!g.player().body.on_ground || g.teleporting()) {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    let here = g.player().body.pos;
    let probe = BlockPos::new(
        here.x.floor() as i32 + 2,
        here.y.floor() as i32 + 6,
        here.z.floor() as i32,
    );
    while Instant::now() < deadline && g.block(probe).is_none() {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(5));
    }
    g
}

fn parse_lang(text: &str) -> BTreeMap<&str, &str> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((k, v)) = trimmed.split_once('=') {
            map.insert(k.trim(), v.trim());
        }
    }
    map
}

fn placeholders(value: &str) -> BTreeSet<&str> {
    let mut set = BTreeSet::new();
    let mut rest = value;
    while let Some(open) = rest.find('{') {
        let after = &rest[open + 1..];
        if let Some(close) = after.find('}') {
            set.insert(&after[..close]);
            rest = &after[close + 1..];
        } else {
            break;
        }
    }
    set
}

#[test]
fn sculpt_lang_entries_and_smooth_limit_hints_match() {
    let en = parse_lang(include_str!("../../../assets/packs/default/lang/en_us.txt"));
    let zh = parse_lang(include_str!("../../../assets/packs/default/lang/zh_cn.txt"));

    let en_keys: BTreeSet<_> = en
        .keys()
        .copied()
        .filter(|k| k.starts_with("play.sculpt."))
        .collect();
    let zh_keys: BTreeSet<_> = zh
        .keys()
        .copied()
        .filter(|k| k.starts_with("play.sculpt."))
        .collect();
    assert_eq!(en_keys, zh_keys, "play.sculpt.* keys diverged");
    for key in en_keys {
        assert_eq!(
            placeholders(en[key]),
            placeholders(zh[key]),
            "placeholder mismatch for {key}"
        );
    }

    let max_str = MAX_SMOOTH_ITERATIONS.to_string();
    assert!(en["play.sculpt.help"].contains(&max_str));
    assert!(zh["play.sculpt.help"].contains(&max_str));
}

#[test]
fn play_sculpt_enforces_smooth_limit_and_stateful_cut_paste_symmetry() {
    let mut game = settled_game();
    game.set_sculpt_allowed(true);

    let here = game.player().body.pos;
    let base = BlockPos::new(
        here.x.floor() as i32,
        here.y.floor() as i32,
        here.z.floor() as i32,
    );
    let stone = game.registry().lookup("base:stone").unwrap();
    let chest = game.registry().lookup("base:chest").unwrap();

    game.run_sculpt(SculptRequest::Pos1(Some([base.x, base.y + 4, base.z])))
        .unwrap();
    game.run_sculpt(SculptRequest::Pos2(Some([base.x + 2, base.y + 6, base.z])))
        .unwrap();

    assert!(game
        .run_sculpt(SculptRequest::Smooth {
            iterations: MAX_SMOOTH_ITERATIONS,
        })
        .is_ok());
    for bad in [MAX_SMOOTH_ITERATIONS + 1, u32::MAX] {
        assert!(game
            .run_sculpt(SculptRequest::Smooth { iterations: bad })
            .is_err());
        assert!(game
            .run_sculpt(SculptRequest::Brush(SculptBrushRequest::Smooth {
                radius: 2,
                iterations: bad,
            }))
            .is_err());
    }

    let p_a = BlockPos::new(base.x, base.y + 4, base.z);
    let p_chest = BlockPos::new(base.x + 1, base.y + 4, base.z);
    let p_b = BlockPos::new(base.x + 2, base.y + 4, base.z);
    game.set_block(p_a, stone).expect("chunk loaded for p_a");
    game.set_block(p_chest, chest)
        .expect("chunk loaded for p_chest");
    game.set_block(p_b, stone).expect("chunk loaded for p_b");

    game.run_sculpt(SculptRequest::Pos1(Some([p_a.x, p_a.y, p_a.z])))
        .unwrap();
    game.run_sculpt(SculptRequest::Pos2(Some([p_b.x, p_b.y, p_b.z])))
        .unwrap();
    game.run_sculpt(SculptRequest::Cut).unwrap();

    assert_eq!(game.block(p_a), Some(AIR));
    assert_eq!(game.block(p_chest), Some(chest));
    assert_eq!(game.block(p_b), Some(AIR));

    game.run_sculpt(SculptRequest::Paste { ignore_air: false })
        .unwrap();
    assert_eq!(game.block(p_a), Some(stone));
    assert_eq!(game.block(p_chest), Some(chest));
    assert_eq!(game.block(p_b), Some(stone));

    game.run_sculpt(SculptRequest::Undo { steps: 2 }).unwrap();
    assert_eq!(game.block(p_a), Some(stone));
    assert_eq!(game.block(p_chest), Some(chest));
    assert_eq!(game.block(p_b), Some(stone));

    game.run_sculpt(SculptRequest::Redo { steps: 2 }).unwrap();
    assert_eq!(game.block(p_a), Some(stone));
    assert_eq!(game.block(p_chest), Some(chest));
    assert_eq!(game.block(p_b), Some(stone));
}
