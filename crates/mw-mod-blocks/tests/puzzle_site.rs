//! 窗口谜题站点：经命令开局、操作、通过与冷却，存档往返。期望值按规则手算。

use mw_items::tools_puzzle_vaults_later::{sequence, sweep};
use mw_mod_blocks::puzzles::site::{Play, Puzzle, ATTEMPTS, LOCKOUT_MS};
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::Site;

fn board(kind: &str, seed: u64) -> Puzzle {
    let mut p = Puzzle::place(&[kind]).unwrap();
    p.edit("start", &[&seed.to_string()]).unwrap();
    p
}

fn roundtrip(p: &Puzzle) {
    assert_eq!(&Puzzle::decode(&p.encode()).unwrap(), p);
}

#[test]
fn sudoku_failed_submit_resets_and_locks_after_three() {
    let mut p = board("sudoku", 7);
    let Play::Sudoku { given, .. } = p.play().clone() else {
        panic!("应是数独");
    };
    let empty = given.iter().position(|&v| v == 0).unwrap();
    let fixed = given.iter().position(|&v| v != 0).unwrap();
    assert!(p.edit("cell", &[&fixed.to_string()]).is_err(), "预填格锁定");
    p.edit("mode", &[]).unwrap();
    p.edit("cell", &[&empty.to_string()]).unwrap();
    let Play::Sudoku { cells, .. } = p.play() else {
        panic!("应是数独");
    };
    assert_eq!(cells[empty], 9, "空格减一回到 9");
    for left in [2, 1, 0] {
        p.edit("submit", &[]).unwrap();
        assert_eq!(p.attempts(), left);
    }
    assert!(p.edit("submit", &[]).is_err(), "冷却中不响应");
    roundtrip(&p);
    // 300 秒冷却：差 1 毫秒仍锁着，走满后次数补回 3。
    p.advance(0, LOCKOUT_MS - 1, 0);
    assert_eq!(p.locked_ms(), 1);
    p.advance(LOCKOUT_MS - 1, LOCKOUT_MS, 0);
    assert_eq!((p.locked_ms(), p.attempts()), (0, ATTEMPTS));
}

#[test]
fn sequence_four_levels_win_once_with_four_ingots() {
    let mut p = board("sequence", 11);
    for level in 0..4 {
        assert_eq!(p.sequence().unwrap().0, level);
        for pad in sequence::level_sequence(11, level, 4) {
            p.edit("pad", &[&pad.to_string()]).unwrap();
        }
    }
    assert!(p.solved());
    assert_eq!(p.stock(), vec![("iron_ingot".to_owned(), 4)]);
    roundtrip(&p);
    assert!(p.edit("pad", &["0"]).is_err());
    p.edit("unload", &["iron_ingot", "4"]).unwrap();
    assert!(p.stock().is_empty());
    assert!(p.edit("unload", &["iron_ingot", "1"]).is_err());
}

#[test]
fn sweep_hit_only_resets_and_flagging_every_danger_passes() {
    let mut p = board("sweep", 5);
    let danger = sweep::layout(5, 0, 0, 0, 0);
    let bad: Vec<usize> = (0..25).filter(|&i| danger[i]).collect();
    let safe = (0..25).find(|&i| !danger[i]).unwrap();
    assert_eq!(bad.len(), 4, "第一阶段 4 个危险格");
    p.edit("cell", &[&safe.to_string()]).unwrap();
    assert!(p.number(safe).is_some());
    p.edit("cell", &[&bad[0].to_string()]).unwrap();
    assert!(p.number(safe).is_none(), "踩中后整板重置");
    assert_eq!(p.attempts(), ATTEMPTS, "不扣次数");
    p.edit("mode", &[]).unwrap();
    for i in &bad {
        assert!(!p.solved());
        p.edit("cell", &[&i.to_string()]).unwrap();
    }
    assert!(p.solved());
    roundtrip(&p);
}

#[test]
fn unstarted_boards_and_bad_commands_are_rejected() {
    let mut p = Puzzle::place(&["sweep"]).unwrap();
    assert!(p.edit("cell", &["0"]).is_err());
    assert!(p.edit("submit", &[]).is_err());
    assert!(Puzzle::place(&["other"]).is_err());
    assert!(Puzzle::decode(&[9]).is_err());
    p.edit("start", &["1"]).unwrap();
    assert!(p.edit("start", &["2"]).is_err(), "开过局不能换种子");
}
