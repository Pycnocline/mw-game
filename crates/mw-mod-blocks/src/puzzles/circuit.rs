//! 电路板：读世界里的 6×6 格子，转导线、重算通电、点亮谜题灯。

use super::{wire_name, BOARD, CROSS, LAMP, LAMP_LIT, SOURCE, WIRES};
use mw_items::tools_puzzle_vaults_later::circuit::{Board, Piece, SIZE};
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};

/// 转一下导线之后的板面情况。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rotated {
    /// 板面上通电的谜题灯数。
    pub lit: usize,
    /// 谜题灯总数。
    pub lamps: usize,
    /// 全部谜题灯都通电。
    pub solved: bool,
}

fn name_at(world: &World, reg: &dyn BlockRegistry, p: BlockPos) -> Option<String> {
    reg.def(world.block(p)?).map(|d| d.name.clone())
}

/// 方块名对应的格子内容与已转次数。
fn classify(name: &str) -> (Piece, u8) {
    let Some(key) = name.strip_prefix("base:") else {
        return (Piece::Empty, 0);
    };
    if key == SOURCE {
        return (Piece::Source, 0);
    }
    if key == LAMP || key == LAMP_LIT {
        return (Piece::Lamp, 0);
    }
    if key == CROSS {
        return (Piece::Cross, 0);
    }
    for (k, piece) in WIRES
        .iter()
        .zip([Piece::Straight, Piece::Corner, Piece::Tee])
    {
        if key == *k {
            return (piece, 0);
        }
        if let Some(r) = key.strip_prefix(&format!("{k}_r")) {
            if let Ok(r @ 1..=3) = r.parse::<u8>() {
                return (piece, r);
            }
        }
    }
    (Piece::Empty, 0)
}

fn cell(anchor: BlockPos, r: usize, c: usize) -> BlockPos {
    BlockPos {
        x: anchor.x + 1 + c as i32,
        y: anchor.y,
        z: anchor.z + 1 + r as i32,
    }
}

/// 找包含 `at` 的板面：`at` 落在某个标记块东南侧的 6×6 格内。有多个时取离 `at` 最近（x、z 偏移最小）的一个。
fn find_anchor(world: &World, reg: &dyn BlockRegistry, at: BlockPos) -> Option<BlockPos> {
    let want = format!("base:{BOARD}");
    (1..=SIZE as i32).rev().find_map(|dx| {
        (1..=SIZE as i32).rev().find_map(|dz| {
            let a = BlockPos {
                x: at.x - dx,
                y: at.y,
                z: at.z - dz,
            };
            (name_at(world, reg, a).as_deref() == Some(want.as_str())).then_some(a)
        })
    })
}

fn read(
    world: &World,
    reg: &dyn BlockRegistry,
    anchor: BlockPos,
) -> ([[Piece; SIZE]; SIZE], [[u8; SIZE]; SIZE]) {
    let mut pieces = [[Piece::Empty; SIZE]; SIZE];
    let mut rot = [[0u8; SIZE]; SIZE];
    for r in 0..SIZE {
        for c in 0..SIZE {
            if let Some(n) = name_at(world, reg, cell(anchor, r, c)) {
                (pieces[r][c], rot[r][c]) = classify(&n);
            }
        }
    }
    (pieces, rot)
}

/// 右键 `at` 处的导线块：板面内才转，转后重算通电并点亮或熄灭谜题灯。
/// 电源、灯、十字和板外的方块返回 `None`。
pub fn rotate(world: &mut World, reg: &dyn BlockRegistry, at: BlockPos) -> Option<Rotated> {
    let (piece, rot) = classify(&name_at(world, reg, at)?);
    let key = match piece {
        Piece::Straight => WIRES[0],
        Piece::Corner => WIRES[1],
        Piece::Tee => WIRES[2],
        _ => return None,
    };
    let anchor = find_anchor(world, reg, at)?;
    let next = reg.lookup(&wire_name(key, rot + 1))?;
    world.set_block_with(at, next, reg);
    let (pieces, rots) = read(world, reg, anchor);
    let board = Board::new(pieces, rots);
    let on = board.powered();
    let (mut lit, mut lamps) = (0, 0);
    for r in 0..SIZE {
        for c in 0..SIZE {
            if pieces[r][c] != Piece::Lamp {
                continue;
            }
            lamps += 1;
            lit += usize::from(on[r][c]);
            let target = if on[r][c] { LAMP_LIT } else { LAMP };
            if let Some(id) = reg.lookup(&format!("base:{target}")) {
                world.set_block_with(cell(anchor, r, c), id, reg);
            }
        }
    }
    Some(Rotated {
        lit,
        lamps,
        solved: board.solved(),
    })
}
