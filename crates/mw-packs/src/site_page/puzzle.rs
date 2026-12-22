//! 数独、序列记忆与排查的页面：状态行、盘面格子与按钮。
//!
//! 键以 `cell:格号:字样` 开头的按钮是盘面格子，客户端排成正方形；字样就写在键里。

use super::{SiteAction, SitePage, SiteValue};
use mw_mod_blocks::puzzles::site::{Play, PuzzleKind, PuzzleView, PUZZLE_BLOCKS, PUZZLE_ID};
use mw_runtime::sites::SiteViews;
use mw_runtime::{BlockPos, World};
use std::borrow::Cow;

type Rows = Vec<(Cow<'static, str>, SiteValue)>;

pub(super) fn is_block(name: &str) -> bool {
    PUZZLE_BLOCKS.iter().any(|(b, _)| *b == name)
}

/// 由板的坐标算出棋盘种子（世界种子暂未参与，待平衡）。
fn seed([x, y, z]: [i32; 3]) -> u64 {
    [x, y, z].iter().fold(0x2545_F491_4F6C_DD1D_u64, |s, &v| {
        (s ^ u64::from(v as u32))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .rotate_left(29)
    })
}

fn button(key: impl Into<Cow<'static, str>>, op: &'static str, args: String) -> SiteAction {
    SiteAction {
        key: key.into(),
        target: PUZZLE_ID.into(),
        op: op.into(),
        args: args.into(),
    }
}

pub(super) fn describe(sim: &World, pos: [i32; 3]) -> Option<SitePage> {
    let (_, views) = sim.snapshot::<SiteViews<PuzzleView>>()?;
    let view = views.get(&BlockPos::new(pos[0], pos[1], pos[2]))?;
    let kind = match view.kind() {
        PuzzleKind::Sudoku => "puzzle_sudoku",
        PuzzleKind::Sequence => "puzzle_sequence",
        PuzzleKind::Sweep => "puzzle_sweep",
    };
    let locked = view.locked_ms() > 0;
    let state = match view.play() {
        _ if view.solved() => "puzzle_solved",
        _ if locked => "puzzle_locked",
        Play::Idle => "puzzle_idle",
        _ => "puzzle_playing",
    };
    let mut rows: Rows = vec![("puzzle".into(), SiteValue::Key(state.into()))];
    if view.kind() != PuzzleKind::Sweep {
        let left = view.attempts().to_string();
        rows.push(("puzzle_attempts".into(), SiteValue::Text(left)));
    }
    if locked {
        let secs = view.locked_ms().div_ceil(1000).to_string();
        rows.push(("puzzle_wait".into(), SiteValue::Text(secs)));
    }
    let mut actions = Vec::new();
    if !view.solved() && !locked {
        play(view, pos, &mut rows, &mut actions);
    }
    Some(SitePage {
        kind: kind.into(),
        rows,
        actions,
    })
}

fn play(view: &PuzzleView, pos: [i32; 3], rows: &mut Rows, actions: &mut Vec<SiteAction>) {
    let cell = |i: usize, face: String| button(format!("cell:{i}:{face}"), "cell", i.to_string());
    let mode = |key: &'static str| button(key, "mode", String::new());
    match view.play() {
        Play::Idle => actions.push(button("puzzle_start", "start", seed(pos).to_string())),
        Play::Sudoku { given, cells } => {
            for (i, &v) in cells.iter().enumerate() {
                let face = match v {
                    0 => String::new(),
                    n if given[i] != 0 => format!("[{n}]"),
                    n => n.to_string(),
                };
                actions.push(cell(i, face));
            }
            actions.push(mode(if view.alt() {
                "puzzle_mode_minus"
            } else {
                "puzzle_mode_plus"
            }));
            actions.push(button("puzzle_submit", "submit", String::new()));
        }
        Play::Sequence { .. } => {
            let Some((level, mistakes, lit)) = view.sequence() else {
                return;
            };
            rows.push((
                "puzzle_level".into(),
                SiteValue::Text((level + 1).to_string()),
            ));
            rows.push((
                "puzzle_mistakes".into(),
                SiteValue::Text(mistakes.to_string()),
            ));
            if let Some(seq) = lit {
                let seq: Vec<String> = seq.iter().map(|p| (p + 1).to_string()).collect();
                rows.push(("puzzle_sequence".into(), SiteValue::Text(seq.join(" "))));
            } else {
                actions.push(button("puzzle_show", "show", String::new()));
            }
            for (i, key) in ["puzzle_pad1", "puzzle_pad2", "puzzle_pad3", "puzzle_pad4"]
                .into_iter()
                .enumerate()
            {
                actions.push(button(key, "pad", i.to_string()));
            }
        }
        Play::Sweep { flagged, .. } => {
            for i in 0..25 {
                let face = match view.number(i) {
                    Some(n) => n.to_string(),
                    None if (flagged >> i) & 1 == 1 => "!".to_owned(),
                    None => String::new(),
                };
                actions.push(cell(i, face));
            }
            actions.push(mode(if view.alt() {
                "puzzle_mode_flag"
            } else {
                "puzzle_mode_reveal"
            }));
        }
    }
}
