//! Cargo moving inside pipes and belts, drawn as small cubes. The scene only
//! knows plain integers; the caller converts logistics data into these marks.
use super::Cube;

/// One packet inside one route cell. `from` and `to` are neighbour cells.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CargoMark {
    pub cell: [i32; 3],
    pub from: Option<[i32; 3]>,
    pub to: Option<[i32; 3]>,
    /// 0 at the entry edge, 1000 at the exit edge.
    pub permille: u32,
    pub count: u32,
    pub color: u32,
}

/// Fill level of one fluid pipe cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FluidMark {
    pub cell: [i32; 3],
    pub fill_permille: u32,
    pub color: u32,
}

const PIPE_SIDE: f32 = 0.5;

fn center(c: [i32; 3]) -> [f32; 3] {
    c.map(|v| v as f32 + 0.5)
}

fn toward(c: [i32; 3], n: [i32; 3], k: f32) -> [f32; 3] {
    let (a, b) = (center(c), center(n));
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * k)
}

/// Where a packet sits. Entry and exit edges are cell-face midpoints; a side
/// with no neighbour mirrors the other one so a straight run stays straight.
fn position(m: &CargoMark) -> [f32; 3] {
    let mid = center(m.cell);
    let (entry, exit) = match (m.from, m.to) {
        (Some(f), Some(t)) => (toward(m.cell, f, 0.5), toward(m.cell, t, 0.5)),
        (None, Some(t)) => (toward(m.cell, t, -0.5), toward(m.cell, t, 0.5)),
        (Some(f), None) => (toward(m.cell, f, 0.5), toward(m.cell, f, -0.5)),
        (None, None) => (mid, mid),
    };
    let k = m.permille.min(1_000) as f32 / 1_000.;
    [0, 1, 2].map(|i| entry[i] + (exit[i] - entry[i]) * k)
}

/// One cube per packet, a little bigger for fuller packets.
pub fn cargo_cubes(marks: &[CargoMark]) -> Vec<Cube> {
    marks
        .iter()
        .map(|m| {
            let side = 0.14 + 0.04 * m.count.min(8) as f32;
            Cube {
                center: position(m).map(f64::from),
                size: [side; 3],
                color: m.color,
                glow: 0.,
            }
        })
        .collect()
}

/// A liquid column rising from the pipe floor. Empty pipes draw nothing.
pub fn fluid_cubes(marks: &[FluidMark]) -> Vec<Cube> {
    marks
        .iter()
        .filter(|m| m.fill_permille > 0)
        .map(|m| {
            let h = PIPE_SIDE * m.fill_permille.min(1_000) as f32 / 1_000.;
            let [x, y, z] = center(m.cell);
            let floor = y - PIPE_SIDE / 2.;
            Cube {
                center: [f64::from(x), f64::from(floor + h / 2.), f64::from(z)],
                size: [PIPE_SIDE * 0.8, h, PIPE_SIDE * 0.8],
                color: m.color,
                glow: 0.1,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mark(from: Option<[i32; 3]>, to: Option<[i32; 3]>, permille: u32) -> CargoMark {
        CargoMark {
            cell: [1, 0, 0],
            from,
            to,
            permille,
            count: 4,
            color: 0xffffff,
        }
    }

    #[test]
    fn packet_moves_from_entry_edge_to_exit_edge() {
        let (f, t) = (Some([0, 0, 0]), Some([2, 0, 0]));
        assert_eq!(position(&mark(f, t, 0)), [1.0, 0.5, 0.5]);
        assert_eq!(position(&mark(f, t, 500)), [1.5, 0.5, 0.5]);
        assert_eq!(position(&mark(f, t, 1_000)), [2.0, 0.5, 0.5]);
    }

    #[test]
    fn open_ends_continue_straight_and_lone_cell_centres() {
        assert_eq!(position(&mark(None, Some([2, 0, 0]), 0)), [1.0, 0.5, 0.5]);
        assert_eq!(
            position(&mark(Some([0, 0, 0]), None, 1_000)),
            [2.0, 0.5, 0.5]
        );
        assert_eq!(position(&mark(None, None, 700)), [1.5, 0.5, 0.5]);
        assert_eq!(position(&mark(None, None, 5_000)), [1.5, 0.5, 0.5]);
    }

    #[test]
    fn corners_cut_between_the_two_face_midpoints() {
        let p = position(&mark(Some([0, 0, 0]), Some([1, 0, 1]), 500));
        assert_eq!(p, [1.25, 0.5, 0.75]);
    }

    #[test]
    fn size_grows_with_count_and_is_capped_and_repeatable() {
        let mut m = mark(None, None, 0);
        let sizes: Vec<f32> = [1, 4, 8, 99]
            .iter()
            .map(|&c| {
                m.count = c;
                cargo_cubes(&[m])[0].size[0]
            })
            .collect();
        assert!(sizes[0] < sizes[1] && sizes[1] < sizes[2]);
        assert_eq!(sizes[2], sizes[3]);
        assert_eq!(cargo_cubes(&[m]), cargo_cubes(&[m]));
    }

    #[test]
    fn fluid_rises_from_the_floor_and_empty_draws_nothing() {
        let mk = |f| FluidMark {
            cell: [0, 0, 0],
            fill_permille: f,
            color: 0x2060ff,
        };
        assert!(fluid_cubes(&[mk(0)]).is_empty());
        let half = fluid_cubes(&[mk(500)])[0];
        let full = fluid_cubes(&[mk(1_000)])[0];
        let bottom = |c: &Cube| c.center[1] - f64::from(c.size[1]) / 2.;
        assert_eq!(bottom(&half), bottom(&full));
        assert_eq!(half.size[1] * 2., full.size[1]);
    }
}
