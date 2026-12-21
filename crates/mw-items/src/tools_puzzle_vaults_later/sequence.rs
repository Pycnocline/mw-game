//! 序列记忆谜题：共 4 关，长度 4、6、8、10；允许失误 2 次，第 3 次失误即失败。

/// 各关的序列长度。
pub const LEVEL_LENGTHS: [usize; 4] = [4, 6, 8, 10];
/// 允许的失误次数。
pub const MISTAKES_ALLOWED: u32 = 2;

/// 一次输入的结果。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// 按对了，本关还没完。
    Correct,
    /// 按错了，记一次失误，仍可继续（该步需重按）。
    Mistake,
    /// 本关输入完毕，进入下一关。
    LevelDone,
    /// 四关全部完成。
    Won,
    /// 失误超过允许次数，失败（板面重置）。
    Failed,
}

/// 由种子给出第 `level`（从 0 起）关的序列，每项在 `0..pads` 内；`pads`（按键数）说明列没给，由调用方传入。
pub fn level_sequence(seed: u64, level: usize, pads: u32) -> Vec<u32> {
    let mut s = seed ^ ((level as u64 + 1) << 32);
    (0..LEVEL_LENGTHS.get(level).copied().unwrap_or(0))
        .map(|_| {
            s = s.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = s;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            ((z ^ (z >> 31)) % pads.max(1) as u64) as u32
        })
        .collect()
}

/// 序列记忆的进行状态。
#[derive(Clone, Debug)]
pub struct Game {
    seed: u64,
    pads: u32,
    level: usize,
    pos: usize,
    mistakes: u32,
}

impl Game {
    /// 开始新局。
    pub fn new(seed: u64, pads: u32) -> Self {
        Game {
            seed,
            pads,
            level: 0,
            pos: 0,
            mistakes: 0,
        }
    }

    /// 当前关（从 0 起）。
    pub fn level(&self) -> usize {
        self.level
    }

    /// 已失误次数。
    pub fn mistakes(&self) -> u32 {
        self.mistakes
    }

    /// 按下一个键。
    pub fn press(&mut self, pad: u32) -> Step {
        if self.level >= LEVEL_LENGTHS.len() {
            return Step::Won;
        }
        let seq = level_sequence(self.seed, self.level, self.pads);
        if seq[self.pos] != pad {
            self.mistakes += 1;
            if self.mistakes > MISTAKES_ALLOWED {
                *self = Game::new(self.seed, self.pads);
                return Step::Failed;
            }
            return Step::Mistake;
        }
        self.pos += 1;
        if self.pos < seq.len() {
            return Step::Correct;
        }
        self.pos = 0;
        self.level += 1;
        if self.level == LEVEL_LENGTHS.len() {
            Step::Won
        } else {
            Step::LevelDone
        }
    }
}
