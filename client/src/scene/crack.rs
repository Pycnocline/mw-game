//! Mining cracks drawn as thin dark strips on the faces of the target cell.
//! The pattern depends only on the cell and the stage, so it never flickers.

use super::Cube;
use mw_player::crack_stage;

/// 三维方块格坐标。
pub type Cell = [i32; 3];

const DARK: u32 = 0x0b0f13;

fn next(state: &mut u32) -> f32 {
    *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*state >> 8) as f32 / (1u32 << 24) as f32
}

/// Add the strips for a block mined to `fraction` (0..1). Stage 0 adds none.
pub fn crack(cell: Cell, fraction: f32, out: &mut Vec<Cube>) {
    let stage = crack_stage(fraction) as usize;
    let mut rng = (cell[0] as u32).wrapping_mul(73_856_093)
        ^ (cell[1] as u32).wrapping_mul(19_349_663)
        ^ (cell[2] as u32).wrapping_mul(83_492_791);
    let mut strips = Vec::new();
    for _ in 0..stage * 3 {
        let face = (next(&mut rng) * 6.0) as usize % 6;
        let (axis, sign) = (face / 2, if face % 2 == 0 { 1.0 } else { -1.0 });
        let along = (axis + 1 + (next(&mut rng) > 0.5) as usize) % 3;
        let across = 3 - axis - along;
        let mut center = cell.map(|v| v as f32 + 0.5);
        center[axis] += sign * 0.505;
        center[along] += (next(&mut rng) - 0.5) * 0.6;
        center[across] += (next(&mut rng) - 0.5) * 0.8;
        let mut size = [0.0; 3];
        size[axis] = 0.012;
        size[along] = 0.18 + next(&mut rng) * 0.3;
        size[across] = 0.035;
        strips.push(Cube {
            center,
            size,
            color: DARK,
            glow: 0.0,
        });
    }
    out.extend(strips);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cracks_grow_with_progress_and_stay_on_the_block_surface() {
        let count = |f| {
            let mut v = Vec::new();
            crack([2, 0, 3], f, &mut v);
            v
        };
        assert!(count(0.05).is_empty());
        let (half, full) = (count(0.5), count(1.0));
        assert!(!half.is_empty() && half.len() < full.len());
        assert_eq!(count(0.5), half, "the pattern is stable between frames");
        for c in &full {
            let local: Vec<f32> = (0..3).map(|i| c.center[i] - [2.5, 0.5, 3.5][i]).collect();
            assert!(local.iter().all(|d| d.abs() <= 0.506));
            assert!(local.iter().any(|d| d.abs() > 0.5), "strip sits on a face");
        }
    }
}
