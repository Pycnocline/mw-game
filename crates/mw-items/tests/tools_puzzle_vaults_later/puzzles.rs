//! 四种谜题的验收：数独、序列记忆、电路连线、排查。

use crate::fields;
use mw_items::tools_puzzle_vaults_later::{circuit, sequence, sudoku, sweep};
use serde_json::json;

const SOLVED: [&str; 9] = [
    "534678912",
    "672195348",
    "198342567",
    "859761423",
    "426853791",
    "713924856",
    "961537284",
    "287419635",
    "345286179",
];

fn solved() -> sudoku::Grid {
    let mut g = [0u8; sudoku::CELLS];
    for (r, row) in SOLVED.iter().enumerate() {
        for (c, ch) in row.bytes().enumerate() {
            g[r * 9 + c] = ch - b'0';
        }
    }
    g
}

#[test]
fn sudoku_is_9x9_and_seeded_puzzle_is_unique() {
    assert_eq!(fields("base:vault_room_sudoku")["size"], 9);
    assert_eq!(sudoku::CELLS, 81);
    assert!(sudoku::is_solved(&solved()));
    let p = sudoku::puzzle_from_seed(7, 30);
    assert_eq!(p, sudoku::puzzle_from_seed(7, 30), "同种子同谜题");
    assert_ne!(p, sudoku::puzzle_from_seed(8, 30), "预填值由种子决定");
    assert!(p.iter().filter(|&&v| v != 0).count() >= 30);
    assert!(p.contains(&0), "确实挖了空");
    assert!(sudoku::has_unique_solution(&p), "需要唯一解");
    assert_eq!(sudoku::count_solutions(&[0; 81], 2), 2, "空盘不唯一");
}

#[test]
fn sudoku_board_right_click_adds_and_sneak_subtracts() {
    let mut g = solved();
    g[0] = 0;
    g[40] = 0;
    assert!(sudoku::has_unique_solution(&g));
    let mut b = sudoku::Board::new(g);
    assert!(!b.press(1, false), "预填格不动");
    assert!(b.press(0, false));
    assert_eq!(b.cells()[0], 1);
    assert!(b.press(0, true));
    assert!(b.press(0, true));
    assert_eq!(b.cells()[0], 9, "0 再减一到 9");
    for _ in 0..6 {
        b.press(0, false);
    }
    assert_eq!(b.cells()[0], 5, "9 加一回 0，再加到 5");
    assert!(!b.submit(), "第 40 格仍空，验证失败并重置");
    assert_eq!(b.cells()[0], 0);
    for _ in 0..5 {
        b.press(0, false);
    }
    for _ in 0..solved()[40] {
        b.press(40, false);
    }
    assert!(b.submit());
}

#[test]
fn sequence_has_four_levels_and_two_mistakes_allowed() {
    let f = fields("base:vault_board_sequence");
    assert_eq!(f["lengths"], json!([4, 6, 8, 10]));
    assert_eq!(f["mistakes_allowed"], 2);
    for (lv, n) in [4, 6, 8, 10].into_iter().enumerate() {
        let s = sequence::level_sequence(5, lv, 4);
        assert_eq!(s.len(), n);
        assert!(s.iter().all(|&p| p < 4));
    }
    let mut g = sequence::Game::new(5, 4);
    let wrong = (sequence::level_sequence(5, 0, 4)[0] + 1) % 4;
    assert_eq!(g.press(wrong), sequence::Step::Mistake);
    assert_eq!(g.press(wrong), sequence::Step::Mistake);
    assert_eq!(g.mistakes(), 2);
    assert_eq!(g.press(wrong), sequence::Step::Failed, "第 3 次失误失败");
    assert_eq!((g.level(), g.mistakes()), (0, 0), "失败后重置");
}

#[test]
fn sequence_clears_all_four_levels() {
    let mut g = sequence::Game::new(9, 6);
    for lv in 0..4 {
        let seq = sequence::level_sequence(9, lv, 6);
        for (i, &p) in seq.iter().enumerate() {
            let step = g.press(p);
            let want = if i + 1 < seq.len() {
                sequence::Step::Correct
            } else if lv == 3 {
                sequence::Step::Won
            } else {
                sequence::Step::LevelDone
            };
            assert_eq!(step, want);
        }
    }
    assert_eq!(g.mistakes(), 0);
}

#[test]
fn circuit_wire_openings_rotate_clockwise() {
    use circuit::Piece::*;
    assert_eq!(fields("base:vault_board_circuit")["grid"], json!([6, 6]));
    assert_eq!(circuit::SIZE, 6);
    assert_eq!(Straight.openings(0), circuit::N | circuit::S);
    assert_eq!(Straight.openings(1), circuit::E | circuit::W);
    assert_eq!(Corner.openings(1), circuit::E | circuit::S);
    assert_eq!(Corner.openings(3), circuit::W | circuit::N);
    assert_eq!(Tee.openings(1), circuit::N | circuit::E | circuit::S);
    assert_eq!(Cross.openings(1), 15);
    assert_eq!(Tee.wire_id().as_deref(), Some("base:vault_wire_tee"));
    assert_eq!(Lamp.wire_id(), None);
}

#[test]
fn circuit_lights_lamps_after_rotating() {
    use circuit::Piece::*;
    // 电源(0,0) - 直线(0,1) - 转角(0,2)，转角向下接灯(1,2)。
    let mut p = [[Empty; 6]; 6];
    p[0][..3].copy_from_slice(&[Source, Straight, Corner]);
    p[1][2] = Lamp;
    let mut b = circuit::Board::new(p, [[0; 6]; 6]);
    assert!(!b.solved(), "直线竖着，路不通");
    assert!(b.rotate(0, 1), "直线转一次变东西向");
    assert!(!b.solved(), "转角开口北东，接不到西边");
    assert!(b.rotate(0, 2), "转角开口东南");
    assert!(!b.solved());
    assert!(b.rotate(0, 2), "转角开口南西：西接直线，南接灯");
    assert!(b.solved());
    assert_eq!(b.steps(), 3);
    assert!(b.powered()[1][2]);
    assert!(!b.rotate(0, 0) && !b.rotate(1, 2), "电源与灯不可转");
    assert_eq!(b.steps(), 3, "不可转不计步");
}

#[test]
fn circuit_reward_grade_counts_thresholds_met() {
    assert_eq!(circuit::reward_grade(1, &[1, 3, 5]), 3);
    assert_eq!(circuit::reward_grade(4, &[1, 3, 5]), 1);
    assert_eq!(circuit::reward_grade(6, &[1, 3, 5]), 0);
}

#[test]
fn sweep_danger_count_follows_stage_and_layout_is_seeded() {
    assert_eq!(
        fields("base:vault_board_sweep")["danger_by_stage"],
        json!([4, 6, 8])
    );
    assert_eq!(sweep::SIZE, 5);
    for (stage, n) in [(0, 4), (1, 6), (2, 8), (5, 8)] {
        assert_eq!(sweep::danger_count(stage), n);
        let l = sweep::layout(1, 10, 64, -3, stage);
        assert_eq!(l.iter().filter(|&&d| d).count(), n);
        assert_eq!(l, sweep::layout(1, 10, 64, -3, stage), "同输入同布局");
    }
    assert_ne!(
        sweep::layout(1, 10, 64, -3, 2),
        sweep::layout(1, 11, 64, -3, 2)
    );
    assert_ne!(
        sweep::layout(1, 10, 64, -3, 2),
        sweep::layout(2, 10, 64, -3, 2)
    );
}

#[test]
fn sweep_reveal_counts_neighbors_and_hit_only_resets() {
    let mut d = [false; 25];
    for i in [0, 1, 12, 24] {
        d[i] = true;
    }
    let mut b = sweep::Board::new(d);
    // 格 6（第 1 行第 1 列）八邻含 0、1、12 三个危险格。
    assert_eq!(b.reveal(6), sweep::Reveal::Safe(3));
    assert_eq!(b.reveal(6), sweep::Reveal::Ignored);
    assert_eq!(b.neighbors(18), 2, "格 18 八邻含 12 与 24");
    assert!(b.toggle_flag(0));
    assert!(!b.toggle_flag(6), "已翻开的格不能标");
    assert_eq!(b.reveal(0), sweep::Reveal::Ignored, "已标记的格不翻");
    assert!(b.toggle_flag(0));
    assert_eq!(b.reveal(1), sweep::Reveal::Reset, "踩中只重置");
    assert_eq!(b.reveal(6), sweep::Reveal::Safe(3), "重置后可再翻");
    for i in [0, 1, 12] {
        b.toggle_flag(i);
    }
    assert!(!b.solved(), "还差一个");
    b.toggle_flag(24);
    assert!(b.solved());
    b.toggle_flag(5);
    assert!(!b.solved(), "多标也不通过");
}
