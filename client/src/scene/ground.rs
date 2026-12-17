//! Editable soil, paving, and markers. Hashing by cell keeps vegetation fixed
//! across nearby construction or demolition.
use super::{Block, Cell, Model, World, DIRS, GOLD};

pub(super) fn tile(m: &mut Model, world: &World, cell: Cell, block: Block) {
    let [i, j, k] = cell;
    let [x, y, z] = cell.map(|n| n as f32);
    let above = world.blocks.contains_key(&[i, j + 1, k]);
    match block {
        Block::Rock => {
            let exposed = DIRS.into_iter().any(|offset| {
                let other = std::array::from_fn(|a| cell[a] + offset[a]);
                !matches!(
                    world.blocks.get(&other),
                    Some(Block::Rock | Block::Grass | Block::Plate)
                )
            });
            if exposed {
                let index = (i + j + k).rem_euclid(3) as usize;
                let color = [0x6e7c84, 0x827f79, 0x697783][index];
                m.add([x + 0.5, y + 0.5, z + 0.5], [1.; 3], color);
            }
        }
        Block::Grass => {
            let seed = (i * 2197 + j * 571 + k * 997) as u32;
            let bits = seed.wrapping_mul(0x9e3779b9);
            let color = [0x84ae53, 0x9dbb51, 0x88b85d, 0x91b551][(bits >> 30) as usize];
            m.add([x + 0.5, y + 0.4, z + 0.5], [1., 0.8, 1.], 0x886445);
            m.add([x + 0.5, y + 0.9, z + 0.5], [1., 0.2, 1.], color);
            if j == -1 && !above && bits & 0x1000 != 0 {
                let u = x + 0.2 + ((bits >> 6) & 15) as f32 * 0.035;
                let v = z + 0.2 + ((bits >> 17) & 15) as f32 * 0.04;
                sprig(m, u, v, bits);
            }
        }
        Block::Plate => plate(m, i, y, k, above),
        _ => unreachable!(),
    }
}

fn sprig(m: &mut Model, x: f32, z: f32, bits: u32) {
    let t = 0.075 + ((bits >> 20) & 15) as f32 * 0.005;
    m.add([x - 0.056, t * 0.45, z], [0.052, t * 0.9, 0.058], 0x7cb039);
    m.add([x, t, z + 0.04], [0.052, t * 2., 0.055], 0x5e8e42);
    m.add(
        [x + 0.058, t * 0.68, z + 0.02],
        [0.053, t * 1.36, 0.05],
        0xcbe469,
    );
    if bits & 3 == 0 {
        let tint = if bits & 0x8000 != 0 {
            0xff672c
        } else {
            0xfffaeb
        };
        m.add([x, t * 2., z + 0.04], [0.16, 0.085, 0.08], tint);
        m.add([x, t * 2., z + 0.04], [0.08, 0.091, 0.16], tint);
        m.add([x, t * 2. + 0.05, z + 0.04], [0.072, 0.036, 0.072], GOLD);
    }
}

fn plate(m: &mut Model, i: i32, y: f32, k: i32, above: bool) {
    let x = i as f32 + 0.5;
    let z = k as f32 + 0.5;
    let floor = y == -1. && (-7..7).contains(&i) && (-3..6).contains(&k);
    let berth = floor && (k == 0 || k == -1);
    let shades = [0x99afb8, 0xa2b6bb, 0xa4b5bc, 0x9fb3ba];
    let color = if berth {
        0x617687
    } else {
        shades[(i * 917 + k * 349).unsigned_abs() as usize % 4]
    };
    m.add([x, y + 0.466, z], [1., 0.932, 1.], 0x506470);
    m.add([x, y + 0.965, z], [0.985, 0.07, 0.985], color);
    if !floor {
        return;
    }
    let side = i == -7 || i == 6;
    let end = k == -3 || k == 5;
    if side {
        m.add([x, 0.003, z], [0.098, 0.006, 1.], GOLD);
    }
    if end {
        let (offset, width) = match i {
            -7 => (0.275, 0.45),
            6 => (-0.275, 0.45),
            _ => (0., 1.),
        };
        m.add([x + offset, 0.003, z], [width, 0.006, 0.098], GOLD);
    } else if !side {
        if berth {
            for s in [-0.43, 0.43] {
                m.add([x, 0.003, z + s], [0.82, 0.006, 0.026], 0xb9ccd0);
            }
        } else if k == 1 || k == -2 {
            let dz = if k == 1 { -0.38 } else { 0.38 };
            m.add([x, 0.003, z + dz], [0.72, 0.006, 0.057], 0xffedc6);
        }
        if !above && !berth {
            for d in [-0.425, 0.425] {
                m.add([x + d, 0.002, z + d], [0.042, 0.004, 0.042], 0x647c87);
            }
        }
    }
}
