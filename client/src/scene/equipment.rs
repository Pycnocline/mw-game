//! Stationary machine frames. Gaps in the castings leave space for actuators.
use super::{Block, Model, FRAME, GOLD, INK, RED, SILVER, STEEL, TEAL, WHITE};

pub(super) fn build(m: &mut Model, block: Block) {
    for side in [-1., 1.] {
        let x = 16. + 10. * side;
        m.add([x, 1., 16.], [7., 2., 28.], INK);
        m.add([x, 2., 16.], [5.5, 1.5, 29.], STEEL);
        if block != Block::Warehouse {
            m.add([16. + side * 14., 16., 16.], [3.5, 9., 9.], FRAME);
            m.add([16. + side * 14.85, 16., 16.], [2., 6., 6.], SILVER);
            m.add([16. + side * 15.5, 16., 16.], [1., 3.5, 3.5], INK);
        }
    }
    m.add([16., 3.5, 16.], [30., 2.5, 30.], FRAME);
    match block {
        Block::Generator => generator(m),
        Block::Press => press(m),
        Block::Assembler => assembler(m),
        Block::Warehouse => warehouse(m),
        _ => unreachable!(),
    }
}

fn generator(m: &mut Model) {
    // Split cowling, oil cap, exhaust and raised radiator grille.
    m.add([16., 14., 15.], [27., 19.7, 24.], 0xd78b19);
    m.add([16., 14.5, 15.], [28., 17., 23.], GOLD);
    m.add([16., 24.5, 15.5], [29., 2.5, 25.4], INK);
    m.add([16., 26., 15.5], [28.5, 2., 24.5], 0xffcf42);
    m.add([12., 27.3, 15.], [15., 1., 17.], FRAME);
    for z in [9., 12., 15., 18., 21.] {
        m.add([12., 28., z], [13.5, 0.8, 1.6], SILVER);
    }
    m.add([25., 27.5, 9.], [6., 1.5, 7.], INK);
    m.add([25., 29.5, 9.], [4., 4., 4.], STEEL);
    m.add([25., 31., 9.], [5., 1.4, 5.], FRAME);
    m.add([25., 31.8, 9.], [3., 0.4, 3.], INK);
    m.add([24.5, 27.8, 22.], [5., 1.8, 5.], FRAME);
    m.add([24.5, 29., 22.], [4., 1.1, 4.], RED);
    m.add([16., 14., 2.6], [24., 16., 1.4], INK);
    for h in [8.5, 11.2, 13.9, 16.6, 19.3] {
        m.add([16., h, 1.7], [22., 1.3, 1.6], STEEL);
    }
    for x in [2., 30.] {
        for z in [7., 25.] {
            m.add([x, 14.5, z], [2., 18., 2.5], WHITE);
        }
        for h in [8., 9.5, 11.] {
            m.add([x, h, 16.], [1., 0.7, 12.], FRAME);
        }
    }
    // A stepped ring around the animated fan.
    for row in -2_i32..=2 {
        let index = row.unsigned_abs() as usize;
        let y = row as f32;
        let rim = [20., 18., 12.][index];
        let inner = [17., 15., 10.][index];
        m.add([13., 14. + y * 4., 27.1], [rim, 4., 1.7], FRAME);
        m.add([13., 14. + y * 3.4, 28.], [inner, 3.4, 0.8], INK);
    }
    m.add([13., 14., 29.7], [5., 5., 2.5], STEEL);
    m.add([13., 14., 31.], [3., 3., 1.3], WHITE);
    m.add([26.5, 15., 27.4], [5., 16., 1.5], FRAME);
    m.add([26.5, 12.8, 28.], [3.5, 6., 0.8], INK);
    for x in [4., 22.] {
        for y in [6., 22.] {
            m.add([x, y, 27.7], [1.4, 1.4, 1.5], WHITE);
        }
    }
}

fn press(m: &mut Model) {
    m.add([16., 5.7, 16.], [29., 3.7, 27.], RED);
    m.add([16., 7.6, 17.], [15., 1.8, 14.], STEEL);
    m.add([16., 5.7, 29.6], [20., 2.8, 0.7], INK);
    for i in 0..5 {
        let x = 7.8 + 4. * i as f32;
        m.add([x, 5.1, 30.], [2.1, 1.3, 0.6], GOLD);
        m.add([x + 0.9, 6.4, 30.], [2.1, 1.3, 0.6], GOLD);
    }
    for side in [-1., 1.] {
        let x = 16. + side * 11.;
        m.add([x, 15., 15.], [5., 19., 19.], 0xc94821);
        m.add([x, 15., 22.], [5.5, 18., 6.], RED);
        m.add([x, 15., 25.5], [3., 17., 2.], INK);
        m.add([x, 15., 26.5], [1.8, 15., 2.8], SILVER);
        m.add([x, 15., 5.], [4., 18., 4.], STEEL);
        for h in [8.4, 22.] {
            m.add([x, h, 25.6], [4.4, 2.6, 5.], FRAME);
        }
        for h in [10., 22.] {
            m.add([x, h, 3.], [2., 2., 1.3], INK);
            m.add([16. + side * 14., h, 15.], [1.5, 1.6, 16.], GOLD);
        }
        for z in [6., 26.] {
            m.add([x, 29.5, z], [2., 1.2, 2.], STEEL);
        }
    }
    m.add([16., 25.5, 16.], [30., 5.5, 27.], RED);
    m.add([16., 28.4, 16.], [29., 1.2, 26.], 0xff8643);
    m.add([16., 29.5, 16.], [13., 2., 13.], FRAME);
    m.add([16., 31., 16.], [10., 1.7, 10.], SILVER);
    m.add([16., 25.5, 29.6], [27., 3., 0.8], INK);
    for x in [6., 9., 12., 15., 18.] {
        m.add([x, 25.5, 30.], [1.8, 1.6, 0.6], WHITE);
    }
}

fn assembler(m: &mut Model) {
    // Roller conveyor with a travelling head on the overhead beam.
    m.add([16., 6., 16.], [29., 5., 27.], TEAL);
    m.add([16., 6.5, 29.5], [23., 3.2, 1.], INK);
    m.add([25., 6.5, 30.2], [3., 1.6, 1.], GOLD);
    m.add([16., 8.5, 17.], [26., 1.5, 15.], INK);
    for i in 0..8 {
        m.add([5.5 + 3. * i as f32, 9., 17.], [2., 1.5, 13.5], SILVER);
    }
    m.add([16., 9., 26.], [27., 2.4, 3.5], WHITE);
    m.add([16., 14., 6.15], [26.8, 11.8, 7.], FRAME);
    m.add([16., 15., 2.5], [25., 8., 1.], TEAL);
    for h in [12.5, 14.8, 17.1] {
        m.add([18., h, 1.7], [15., 1., 1.3], INK);
    }
    for x in [5., 27.] {
        m.add([x, 19., 7.], [5., 22., 7.], WHITE);
        m.add([x, 16., 14.], [4.5, 8., 12.], STEEL);
        m.add([x, 26., 12.], [5.5, 6., 16.4], TEAL);
        m.add([x, 30., 6.5], [4.2, 2.5, 5.], FRAME);
        m.add([x, 26., 20.], [4., 4., 2.], WHITE);
        m.add([x, 26., 21.2], [2., 2., 1.], STEEL);
    }
    m.add([16., 26., 16.], [20., 4., 5.], SILVER);
    m.add([16., 26., 18.6], [19.8, 1.5, 0.6], INK);
    m.add([16., 20., 6.5], [16., 2., 6.5], TEAL);
}

fn warehouse(m: &mut Model) {
    let boards = [0xc37e43, 0xe1a359, 0xd3914c, 0xebb467, 0xcd8545];
    m.add([16., 16.5, 16.], [26., 24., 26.], 0x7f482e);
    for (i, c) in boards.into_iter().enumerate() {
        m.add([16., 7. + 4.6 * i as f32, 16.], [27., 4.25, 27.], c);
        m.add([6.4 + 4.8 * i as f32, 28.7, 16.], [4.55, 1., 24.], c);
    }
    for h in [5.5, 27.5] {
        m.add([16., h, 16.], [29.5, 2.7, 29.5], FRAME);
    }
    for side in [-1., 1.] {
        let x = 16. + side * 10.;
        m.add([x, 17., 16.], [3.4, 25.8, 29.2], STEEL);
        m.add([x, 30., 16.], [3.6, 1.8, 29.], SILVER);
        m.add([16. + side * 13.85, 16., 16.], [4., 8., 9.], FRAME);
        m.add([16. + side * 15.3, 16., 16.], [1.4, 3., 6.], INK);
        for z in [2., 30.] {
            for h in [6., 27.] {
                m.add([x, h, z], [4.5, 4., 2.3], INK);
                m.add([x, h, z + (z - 16.) / 21.], [1.8, 1.8, 1.6], SILVER);
            }
        }
    }
    m.add([16., 16., 29.7], [10., 7., 1.], WHITE);
    m.add([16., 16., 30.2], [7., 3., 0.6], FRAME);
    m.add([16., 16., 2.], [10., 4., 2.], 0xffe2a1);
    m.add([16., 16., 1.], [6., 1.5, 0.6], 0x8d552d);
}
