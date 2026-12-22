//! 谜题板一局的规则转接与只读访问。

use super::{Play, Puzzle, PuzzleKind, LOCKOUT_MS, PADS, SUDOKU_CLUES};
use mw_items::tools_puzzle_vaults_later::{sequence, sudoku, sweep};

fn mask(cells: &[bool]) -> u32 {
    cells
        .iter()
        .enumerate()
        .filter(|(_, &b)| b)
        .fold(0, |m, (i, _)| m | (1 << i))
}

impl Puzzle {
    /// 种类。
    pub fn kind(&self) -> PuzzleKind {
        self.kind
    }

    /// 剩余尝试次数。
    pub fn attempts(&self) -> u8 {
        self.attempts
    }

    /// 冷却还剩的毫秒；0 表示板面可用。
    pub fn locked_ms(&self) -> u64 {
        self.locked_ms
    }

    /// 是否已通过。
    pub fn solved(&self) -> bool {
        self.solved
    }

    /// 是否处于减一（数独）或标记（排查）模式。
    pub fn alt(&self) -> bool {
        self.alt
    }

    /// 盘面。
    pub fn play(&self) -> &Play {
        &self.play
    }

    /// 排查板某格翻开后显示的邻格危险数；没翻开为 `None`。
    pub fn number(&self, i: usize) -> Option<u8> {
        let Play::Sweep {
            danger, revealed, ..
        } = self.play
        else {
            return None;
        };
        let open = i < sweep::SIZE * sweep::SIZE && (revealed >> i) & 1 == 1;
        open.then(|| sweep_board(danger).neighbors(i))
    }

    /// 序列记忆当前进度：（关号，已失误次数，亮着的本关序列）。
    pub fn sequence(&self) -> Option<(usize, u32, Option<Vec<u32>>)> {
        let Play::Sequence { presses, shown } = &self.play else {
            return None;
        };
        let (game, _) = replay(self.seed, presses);
        let level = game.level();
        let lit = shown.then(|| sequence::level_sequence(self.seed, level, PADS));
        Some((level, game.mistakes(), lit))
    }

    pub(super) fn start(&mut self, seed: u64) -> Result<(), String> {
        if self.play != Play::Idle || self.solved {
            return Err("这块板已经开过局".into());
        }
        self.seed = seed;
        self.play = match self.kind {
            PuzzleKind::Sudoku => {
                let given = sudoku::puzzle_from_seed(seed, SUDOKU_CLUES);
                Play::Sudoku {
                    given: Box::new(given),
                    cells: Box::new(given),
                }
            }
            PuzzleKind::Sequence => Play::Sequence {
                presses: Vec::new(),
                shown: true,
            },
            PuzzleKind::Sweep => {
                let layout = sweep::layout(seed, 0, 0, 0, 0);
                Play::Sweep {
                    danger: mask(&layout),
                    revealed: 0,
                    flagged: 0,
                }
            }
        };
        Ok(())
    }

    fn win(&mut self) {
        self.solved = true;
        self.reward = self.kind.reward();
    }

    fn fail(&mut self) {
        self.attempts = self.attempts.saturating_sub(1);
        if self.attempts == 0 {
            self.locked_ms = LOCKOUT_MS;
        }
    }

    pub(super) fn cell(&mut self, i: usize) -> Result<(), String> {
        let alt = self.alt;
        match &mut self.play {
            Play::Sudoku { given, cells } => {
                if i >= sudoku::CELLS || given[i] != 0 {
                    return Err("这一格不能改".into());
                }
                cells[i] = (cells[i] + if alt { 9 } else { 1 }) % 10;
            }
            Play::Sweep {
                danger,
                revealed,
                flagged,
            } => {
                if i >= sweep::SIZE * sweep::SIZE || (*revealed >> i) & 1 == 1 {
                    return Err("这一格不能动".into());
                }
                if alt {
                    *flagged ^= 1 << i;
                } else if (*flagged >> i) & 1 == 1 {
                    return Err("标记过的格不能翻开".into());
                } else if (*danger >> i) & 1 == 1 {
                    // 踩中只重置，不扣次数。
                    (*revealed, *flagged) = (0, 0);
                } else {
                    *revealed |= 1 << i;
                }
                if flagged == danger {
                    self.win();
                }
            }
            _ => return Err("这块板没有格子".into()),
        }
        Ok(())
    }

    pub(super) fn submit(&mut self) -> Result<(), String> {
        let Play::Sudoku { given, cells } = &mut self.play else {
            return Err("这块板不用提交".into());
        };
        if sudoku::is_solved(cells) {
            self.win();
        } else {
            *cells = given.clone();
            self.fail();
        }
        Ok(())
    }

    pub(super) fn pad(&mut self, pad: u8) -> Result<(), String> {
        let seed = self.seed;
        let Play::Sequence { presses, shown } = &mut self.play else {
            return Err("这块板没有按键".into());
        };
        if u32::from(pad) >= PADS {
            return Err("没有这个键".into());
        }
        *shown = false;
        presses.push(pad);
        match replay(seed, presses).1 {
            sequence::Step::Won => self.win(),
            sequence::Step::LevelDone => *shown = true,
            sequence::Step::Failed => {
                presses.clear();
                *shown = true;
                self.fail();
            }
            sequence::Step::Correct | sequence::Step::Mistake => {}
        }
        Ok(())
    }
}

fn replay(seed: u64, presses: &[u8]) -> (sequence::Game, sequence::Step) {
    let mut game = sequence::Game::new(seed, PADS);
    let mut last = sequence::Step::Correct;
    for &p in presses {
        last = game.press(u32::from(p));
    }
    (game, last)
}

fn sweep_board(danger: u32) -> sweep::Board {
    let mut cells = [false; sweep::SIZE * sweep::SIZE];
    for (i, c) in cells.iter_mut().enumerate() {
        *c = (danger >> i) & 1 == 1;
    }
    sweep::Board::new(cells)
}
