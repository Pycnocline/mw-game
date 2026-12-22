//! 数独、序列记忆与排查的站点：一块谜题板一局，经站点页窗口操作，单机与联机同一套命令。
//!
//! 规则取自 `mw_items::tools_puzzle_vaults_later`，这里只管命令、尝试次数、冷却与奖励。
//! 规则没给的数值都是本模块顶部的暂定常量（待平衡）。棋盘种子由页面按板的坐标算出，随 `start` 命令带入。
//! 命令：`start 种子`、`cell 格号`、`mode`、`submit`（数独）、`pad 键号` 与 `show`（序列）、`unload 物品 件数`。

mod codec;
mod ops;

use mw_items::tools_puzzle_vaults_later::sudoku;
use mw_runtime::sites::world_link::Stocked;
use mw_runtime::sites::{parse, Site, Sites};
use mw_runtime::{BuildError, Builder, Module};
use std::num::NonZeroU64;

/// 站点系统与存档域标识。
pub const PUZZLE_ID: &str = "base:vault_puzzle";
/// 数独板、序列记忆板、排查板的方块名与放下时的站点参数。
pub const PUZZLE_BLOCKS: [(&str, &str); 3] = [
    ("base:vault_board_sudoku", "sudoku"),
    ("base:vault_board_sequence", "sequence"),
    ("base:vault_board_sweep", "sweep"),
];
/// 尝试次数（待平衡）。
pub const ATTEMPTS: u8 = 3;
/// 次数用完后板面不响应的游戏毫秒（待平衡）。
pub const LOCKOUT_MS: u64 = 300_000;
/// 数独预填格数（待平衡）。
pub const SUDOKU_CLUES: usize = 40;
/// 序列记忆的按键数（待平衡）。
pub const PADS: u32 = 4;
/// 通过后给的奖励物品（待平衡）。
pub const REWARD_ITEM: &str = "iron_ingot";

/// 谜题种类。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PuzzleKind {
    /// 数独。
    Sudoku,
    /// 序列记忆。
    Sequence,
    /// 排查。
    Sweep,
}

impl PuzzleKind {
    /// 通过一次给的奖励件数（待平衡）。
    pub fn reward(self) -> u32 {
        match self {
            PuzzleKind::Sudoku => 8,
            PuzzleKind::Sequence | PuzzleKind::Sweep => 4,
        }
    }
}

/// 一局的盘面。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Play {
    /// 还没开局。
    Idle,
    /// 数独：预填与当前盘面。
    Sudoku {
        /// 预填盘面。
        given: Box<sudoku::Grid>,
        /// 当前盘面。
        cells: Box<sudoku::Grid>,
    },
    /// 序列记忆：已按过的键，规则按它重演；`shown` 为是否还亮着本关序列。
    Sequence {
        /// 已按过的键（0 起）。
        presses: Vec<u8>,
        /// 是否显示本关序列。
        shown: bool,
    },
    /// 排查：危险、翻开、标记各一位一格。
    Sweep {
        /// 危险格。
        danger: u32,
        /// 已翻开。
        revealed: u32,
        /// 已标记。
        flagged: u32,
    },
}

/// 谜题板站点状态。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Puzzle {
    kind: PuzzleKind,
    seed: u64,
    attempts: u8,
    locked_ms: u64,
    solved: bool,
    /// 数独的减一模式、排查的标记模式。
    alt: bool,
    reward: u32,
    play: Play,
}

/// 页面读的只读视图。
pub type PuzzleView = Puzzle;

impl Site for Puzzle {
    const ID: &'static str = PUZZLE_ID;
    type View = PuzzleView;

    fn place(args: &[&str]) -> Result<Self, String> {
        let kind = match args {
            ["sudoku"] => PuzzleKind::Sudoku,
            ["sequence"] => PuzzleKind::Sequence,
            ["sweep"] => PuzzleKind::Sweep,
            _ => return Err("谜题种类无效".into()),
        };
        Ok(Self {
            kind,
            seed: 0,
            attempts: ATTEMPTS,
            locked_ms: 0,
            solved: false,
            alt: false,
            reward: 0,
            play: Play::Idle,
        })
    }

    fn edit(&mut self, op: &str, args: &[&str]) -> Result<Vec<u8>, String> {
        if let ("unload", [item, n]) = (op, args) {
            let n: u32 = parse(n)?;
            if *item != REWARD_ITEM {
                return Err("板里没有这种东西".into());
            }
            self.reward = self.reward.checked_sub(n).ok_or("奖励不够")?;
            return Ok(Vec::new());
        }
        if self.locked_ms > 0 {
            return Err("板面暂时不响应".into());
        }
        if self.solved {
            return Err("这块板已经通过".into());
        }
        match (op, args) {
            ("start", [seed]) => self.start(parse(seed)?)?,
            ("mode", []) => self.alt = !self.alt,
            ("cell", [i]) => self.cell(parse(i)?)?,
            ("submit", []) => self.submit()?,
            ("pad", [p]) => self.pad(parse(p)?)?,
            ("show", []) => match &mut self.play {
                Play::Sequence { shown, .. } => *shown = true,
                _ => return Err("这块板没有序列".into()),
            },
            _ => return Err("谜题命令无效".into()),
        }
        Ok(Vec::new())
    }

    fn delay_ms(&self, _: u64) -> Option<NonZeroU64> {
        NonZeroU64::new(self.locked_ms.min(1000))
    }

    fn advance(&mut self, from: u64, to: u64, _: u64) -> bool {
        if self.locked_ms == 0 {
            return false;
        }
        self.locked_ms = self.locked_ms.saturating_sub(to.saturating_sub(from));
        if self.locked_ms == 0 {
            self.attempts = ATTEMPTS;
        }
        true
    }

    fn view(&self) -> PuzzleView {
        self.clone()
    }

    fn encode(&self) -> Vec<u8> {
        codec::encode(self)
    }

    fn decode(bytes: &[u8]) -> Result<Self, String> {
        codec::decode(bytes)
    }
}

impl Stocked for Puzzle {
    fn stock(&self) -> Vec<(String, u64)> {
        (self.reward > 0)
            .then(|| (REWARD_ITEM.to_owned(), u64::from(self.reward)))
            .into_iter()
            .collect()
    }
}

/// 谜题板站点模块，供站点宿主装入。
pub struct PuzzleModule;

impl Module for PuzzleModule {
    fn id(&self) -> &'static str {
        PUZZLE_ID
    }
    fn build(&self, b: &mut Builder) -> Result<(), BuildError> {
        let reg = b.registry();
        reg.kind("block");
        reg.ids("block", [PUZZLE_ID.to_owned()])?;
        b.system(Sites::<Puzzle>::new(b.seed()))
    }
}
