//! 芯片：框选封装、转向的副本、读档、拆装，以及封装不成的各种原因。

use mw_circuit::{Cell, Gate, Look, Piece, SheetError, Site, Switch, STEP_MS};

const NORTH: u8 = 0;
const EAST: u8 = 1;
const SOUTH: u8 = 2;
const WEST: u8 = 3;

fn gate(g: Gate, front: u8) -> Piece {
    Piece::Gate(g, Look::Off, front)
}

fn chip(front: u8) -> Piece {
    Piece::Chip { set: false, front }
}

fn lever(on: bool) -> Piece {
    Piece::Switch(Switch::Lever, on)
}

/// 异或板：西、东两侧输入，南侧输出。框是 (0,0,0) 到 (4,0,2)。
fn xor_board(site: &mut Site) {
    for (c, p) in [
        ([0, 0, 1], gate(Gate::Pin, WEST)),
        ([1, 0, 1], Piece::Wire(0)),
        ([2, 0, 1], gate(Gate::Xor, NORTH)),
        ([3, 0, 1], Piece::Wire(0)),
        ([4, 0, 1], gate(Gate::Pin, EAST)),
        ([2, 0, 2], gate(Gate::Pin, NORTH)),
    ] {
        site.edit(c, Some(p));
    }
}

fn xor_sheet(front: u8) -> Vec<u8> {
    let mut site = Site::new();
    xor_board(&mut site);
    site.capture([0; 3], [4, 0, 2], front).unwrap()
}

fn run(site: &mut Site, now: &mut u64, steps: u64) {
    for _ in 0..steps {
        *now += STEP_MS;
        for (c, p) in site.advance(*now, &[]).writes {
            site.edit(c, Some(p));
        }
    }
}

/// 在 `at` 放一片装好 `sheet` 的芯片，两个拉杆接输入侧，灯接输出侧；四种拨法下灯都要对。
fn check_xor(site: &mut Site, at: Cell, front: u8, sheet: &[u8], [a, b, out]: [Cell; 3]) {
    let near = |d: Cell| [at[0] + d[0], at[1], at[2] + d[2]];
    site.edit(at, Some(chip(front)));
    site.edit(near(out), Some(Piece::Lamp(Look::Off)));
    site.program(at, sheet).unwrap();
    let mut now = site.now_ms().unwrap_or(0);
    site.advance(now, &[]);
    for (x, y) in [(false, false), (true, false), (true, true), (false, true)] {
        site.edit(near(a), Some(lever(x)));
        site.edit(near(b), Some(lever(y)));
        run(site, &mut now, 3);
        assert_eq!(site.level(near(out)) > 0, x != y, "朝向 {front}：{x} {y}");
    }
}

const W: Cell = [-1, 0, 0];
const E: Cell = [1, 0, 0];
const N: Cell = [0, 0, -1];
const S: Cell = [0, 0, 1];

#[test]
fn a_packed_board_works_and_its_copies_turn_with_the_block() {
    let sheet = xor_sheet(NORTH);
    let mut site = Site::new();
    check_xor(&mut site, [10, 0, 0], NORTH, &sheet, [W, E, S]);
    check_xor(&mut site, [20, 0, 0], EAST, &sheet, [N, S, W]);
    check_xor(&mut site, [30, 0, 0], SOUTH, &sheet, [E, W, N]);
    check_xor(&mut site, [40, 0, 0], WEST, &sheet, [S, N, E]);
    // 从别的芯片拷贝，和从地上封装是同一张图纸。
    assert_eq!(site.sheet([30, 0, 0]).as_ref(), Some(&sheet));
    // 对着转过的芯片封装，方向仍以世界里的样子为准。
    check_xor(&mut site, [50, 0, 0], EAST, &xor_sheet(EAST), [W, E, S]);
}

/// 自振板：北侧输出，里面每小步翻转。
fn clock(delay: u8) -> Vec<u8> {
    let mut site = Site::new();
    for (c, p) in [
        ([1, 0, 1], gate(Gate::Inverter, WEST)),
        ([2, 0, 1], Piece::Wire(0)),
        ([2, 0, 2], Piece::Wire(0)),
        ([1, 0, 2], gate(Gate::Delay(delay), EAST)),
        ([0, 0, 2], Piece::Wire(0)),
        ([0, 0, 1], Piece::Wire(0)),
        ([2, 0, 0], gate(Gate::Pin, SOUTH)),
    ] {
        site.edit(c, Some(p));
    }
    site.capture([0; 3], [2, 0, 2], NORTH).unwrap()
}

#[test]
fn a_running_chip_continues_the_same_after_a_reload() {
    let sheet = clock(8);
    let start = |site: &mut Site| {
        for x in [0, 10] {
            site.edit([x, 0, 0], Some(chip(NORTH)));
            site.edit([x, 0, -1], Some(Piece::Lamp(Look::Off)));
            site.program([x, 0, 0], &sheet).unwrap();
        }
        site.advance(0, &[]);
    };
    let (mut whole, mut cut) = (Site::new(), Site::new());
    start(&mut whole);
    start(&mut cut);
    let (mut a, mut b) = (0, 0);
    let mut seen = std::collections::BTreeSet::new();
    for _ in 0..40 {
        run(&mut whole, &mut a, 1);
        run(&mut cut, &mut b, 1);
        let bytes = cut.save().unwrap();
        let mut back = Site::load(&bytes).unwrap();
        assert_eq!(back.save().unwrap(), bytes);
        let present = [
            (
                [0, 0, 0],
                Piece::Chip {
                    set: true,
                    front: 0,
                },
            ),
            (
                [10, 0, 0],
                Piece::Chip {
                    set: true,
                    front: 0,
                },
            ),
            ([0, 0, -1], Piece::Lamp(Look::Off)),
            ([10, 0, -1], Piece::Lamp(Look::Off)),
        ];
        back.load_chunk([-16, -16, -16], 32, &present);
        cut = back;
        let levels = |s: &Site| [s.level([0, 0, -1]), s.level([10, 0, -1])];
        assert_eq!(levels(&cut), levels(&whole));
        seen.insert(levels(&whole)[0]);
    }
    assert_eq!(seen.len(), 2, "输出应当有起有落");
    // 两片同样的芯片只存一张图纸。
    let bytes = whole.save().unwrap();
    let times = bytes.windows(sheet.len()).filter(|w| *w == sheet).count();
    assert_eq!(times, 1);
}

#[test]
fn step_length_does_not_change_the_result() {
    let play = |every: u64| {
        let mut site = Site::new();
        site.edit([0, 0, 0], Some(chip(NORTH)));
        site.edit([0, 0, -1], Some(Piece::Wire(0)));
        site.program([0, 0, 0], &clock(4)).unwrap();
        site.advance(0, &[]);
        for now in (every..=6_000).step_by(every as usize) {
            site.advance(now, &[]);
        }
        site.save()
    };
    assert_eq!(play(50), play(10));
    assert_eq!(play(50), play(3_000));
}

#[test]
fn a_broken_chip_forgets_and_a_still_one_goes_quiet() {
    let mut site = Site::new();
    site.edit([0, 0, 0], Some(chip(NORTH)));
    site.edit([-1, 0, 0], Some(lever(true)));
    site.program([0, 0, 0], &xor_sheet(NORTH)).unwrap();
    let mut now = 0;
    site.advance(0, &[]);
    run(&mut site, &mut now, 10);
    // 外观跟着变成装好的样子，静止后长时间推进不必逐步算，也不算机器端口。
    assert!(!site.has_ports());
    let far = now + 1_000_000_000_000;
    site.advance(far, &[]);
    assert_eq!(site.now_ms(), Some(far));
    site.edit([0, 0, 0], None);
    assert_eq!(site.sheet([0, 0, 0]), None);
    // 放回来是空白的；世界里若还写着“装好”，会被改回空白。
    site.edit(
        [0, 0, 0],
        Some(Piece::Chip {
            set: true,
            front: 0,
        }),
    );
    let out = site.advance(far + 500, &[]);
    assert_eq!(out.writes, [([0, 0, 0], chip(NORTH))]);
}

#[test]
fn boards_that_cannot_be_packed_say_why() {
    let mut site = Site::new();
    let pack = |s: &mut Site, max| s.capture([0; 3], max, NORTH).unwrap_err();
    assert_eq!(pack(&mut site, [2, 0, 2]), SheetError::NoPins);
    assert_eq!(pack(&mut site, [64, 0, 0]), SheetError::TooBig);
    assert_eq!(pack(&mut site, [16, 16, 16]), SheetError::TooBig);
    assert_eq!(pack(&mut site, [-1, 0, 0]), SheetError::TooBig);
    let far = [[i32::MIN; 3], [i32::MAX; 3]];
    assert_eq!(site.capture(far[0], far[1], 0), Err(SheetError::TooBig));
    site.edit([0, 0, 0], Some(gate(Gate::Pin, NORTH)));
    assert_eq!(pack(&mut site, [2, 0, 0]), SheetError::ThinPin([0, 0, 0]));
    site.edit([2, 0, 0], Some(gate(Gate::Pin, NORTH)));
    assert!(matches!(pack(&mut site, [2, 0, 2]), SheetError::TwoPins(_)));
    site.edit([1, 0, 1], Some(chip(NORTH)));
    assert_eq!(pack(&mut site, [2, 0, 2]), SheetError::Nested([1, 0, 1]));
    let sheet = xor_sheet(NORTH);
    assert_eq!(site.program([0; 3], &sheet), Err(SheetError::NotChip));
    for cut in 0..sheet.len() {
        assert!(site.program([1, 0, 1], &sheet[..cut]).is_err());
    }
}
