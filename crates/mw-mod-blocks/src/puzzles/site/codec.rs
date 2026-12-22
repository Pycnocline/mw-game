//! 谜题板站点的存档编码：定长头部后接各种盘面。

use super::{Play, Puzzle, PuzzleKind, ATTEMPTS, LOCKOUT_MS, PADS};
use mw_items::tools_puzzle_vaults_later::sudoku::{Grid, CELLS};

/// 一局序列记忆最多按键次数：四关共 28 键，加 2 次失误。
const MAX_PRESSES: usize = 30;

pub(super) fn encode(p: &Puzzle) -> Vec<u8> {
    let mut out = vec![p.kind as u8];
    out.extend_from_slice(&p.seed.to_le_bytes());
    out.push(p.attempts);
    out.extend_from_slice(&p.locked_ms.to_le_bytes());
    out.push(u8::from(p.solved));
    out.push(u8::from(p.alt));
    out.extend_from_slice(&p.reward.to_le_bytes());
    match &p.play {
        Play::Idle => out.push(0),
        Play::Sudoku { given, cells } => {
            out.push(1);
            out.extend_from_slice(&given[..]);
            out.extend_from_slice(&cells[..]);
        }
        Play::Sequence { presses, shown } => {
            out.push(2);
            out.push(u8::from(*shown));
            out.extend_from_slice(presses);
        }
        Play::Sweep {
            danger,
            revealed,
            flagged,
        } => {
            out.push(3);
            for m in [danger, revealed, flagged] {
                out.extend_from_slice(&m.to_le_bytes());
            }
        }
    }
    out
}

fn take<'a>(b: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (head, tail) = b.split_at_checked(n).ok_or("谜题存档不完整")?;
    *b = tail;
    Ok(head)
}

fn byte(b: &mut &[u8], max: u8) -> Result<u8, String> {
    let v = take(b, 1)?[0];
    (v <= max).then_some(v).ok_or("谜题存档取值越界".into())
}

fn u64_of(b: &mut &[u8]) -> Result<u64, String> {
    let mut a = [0; 8];
    a.copy_from_slice(take(b, 8)?);
    Ok(u64::from_le_bytes(a))
}

fn u32_of(b: &mut &[u8]) -> Result<u32, String> {
    let mut a = [0; 4];
    a.copy_from_slice(take(b, 4)?);
    Ok(u32::from_le_bytes(a))
}

fn grid(b: &mut &[u8]) -> Result<Box<Grid>, String> {
    let mut g = [0; CELLS];
    g.copy_from_slice(take(b, CELLS)?);
    g.iter()
        .all(|&v| v <= 9)
        .then_some(Box::new(g))
        .ok_or("数独数字越界".into())
}

pub(super) fn decode(mut b: &[u8]) -> Result<Puzzle, String> {
    let b = &mut b;
    let kind = match byte(b, 2)? {
        0 => PuzzleKind::Sudoku,
        1 => PuzzleKind::Sequence,
        _ => PuzzleKind::Sweep,
    };
    let seed = u64_of(b)?;
    let attempts = byte(b, ATTEMPTS)?;
    let locked_ms = u64_of(b)?;
    if locked_ms > LOCKOUT_MS {
        return Err("谜题冷却越界".into());
    }
    let solved = byte(b, 1)? == 1;
    let alt = byte(b, 1)? == 1;
    let reward = u32_of(b)?;
    if reward > kind.reward() {
        return Err("谜题奖励越界".into());
    }
    let play = match (byte(b, 3)?, kind) {
        (0, _) => Play::Idle,
        (1, PuzzleKind::Sudoku) => Play::Sudoku {
            given: grid(b)?,
            cells: grid(b)?,
        },
        (2, PuzzleKind::Sequence) => {
            let shown = byte(b, 1)? == 1;
            let presses = take(b, b.len())?.to_vec();
            if presses.len() > MAX_PRESSES || presses.iter().any(|&p| u32::from(p) >= PADS) {
                return Err("序列按键记录越界".into());
            }
            Play::Sequence { presses, shown }
        }
        (3, PuzzleKind::Sweep) => Play::Sweep {
            danger: u32_of(b)?,
            revealed: u32_of(b)?,
            flagged: u32_of(b)?,
        },
        _ => return Err("谜题盘面与种类不符".into()),
    };
    if !b.is_empty() {
        return Err("谜题存档多出字节".into());
    }
    Ok(Puzzle {
        kind,
        seed,
        attempts,
        locked_ms,
        solved,
        alt,
        reward,
        play,
    })
}
