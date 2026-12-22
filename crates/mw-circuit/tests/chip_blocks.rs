//! 芯片与世界里的方块对得上：内容以方块为准，区块装卸、换成别的方块、没载入时框选都不出错。

use mw_circuit::{Cell, Gate, Look, Piece, SheetError, Site, Switch};

const AT: Cell = [1, 1, 1];

fn chip(set: bool) -> Piece {
    Piece::Chip { set, front: 0 }
}

fn pin() -> Piece {
    Piece::Gate(Gate::Pin, Look::Off, 3)
}

/// 直通板：西进东出。
fn pass() -> Vec<u8> {
    let mut site = Site::new();
    site.edit([0, 0, 0], Some(pin()));
    site.edit([1, 0, 0], Some(pin()));
    site.capture([0; 3], [1, 0, 0], 0).unwrap()
}

/// `AT` 上装好一片。
fn filled() -> Site {
    let mut site = Site::new();
    site.edit(AT, Some(chip(false)));
    assert_eq!(site.program(AT, &pass()), Ok(chip(true)));
    site.edit(AT, Some(chip(true)));
    site.advance(0, &[]);
    assert!(site.sheet(AT).is_some());
    site
}

#[test]
fn a_blank_block_empties_the_chip() {
    let mut site = filled();
    site.edit(AT, Some(chip(false)));
    assert_eq!(site.sheet(AT), None);
    // 存档之后被拆掉又放回空白，读档时只能从方块上看出来。
    let mut back = Site::load(&filled().save().unwrap()).unwrap();
    back.load_chunk([0; 3], 16, &[(AT, chip(false))]);
    assert_eq!(back.sheet(AT), None);
    let mut back = Site::load(&filled().save().unwrap()).unwrap();
    back.load_chunk([0; 3], 16, &[(AT, chip(true))]);
    assert_eq!(back.sheet(AT), Some(pass()));
}

#[test]
fn blank_chips_leave_with_their_chunk() {
    let mut site = Site::new();
    site.edit(AT, Some(chip(false)));
    site.advance(0, &[]);
    site.unload_chunk([0; 3], 16);
    site.load_chunk([0; 3], 16, &[]);
    assert_eq!(site.program(AT, &pass()), Err(SheetError::NotChip));
    assert!(site.is_empty());
}

#[test]
fn a_late_message_for_a_removed_machine_does_not_reach_the_chip() {
    // 先撤端口再放芯片，或者直接盖上去。
    for removed in [true, false] {
        let mut site = Site::new();
        site.advance(0, &[]);
        site.set_port(AT, 1, 0);
        site.advance(50, &[]);
        site.drive_port(AT, 0, 15, 300);
        if removed {
            site.set_port(AT, 0, 0);
        }
        let lamp = [AT[0] + 1, AT[1], AT[2]];
        site.edit(AT, Some(chip(false)));
        site.edit(lamp, Some(Piece::Lamp(Look::Off)));
        site.program(AT, &pass()).unwrap();
        for now in (100..=2_000).step_by(50) {
            site.advance(now, &[]);
            assert_eq!(site.level(lamp), 0);
        }
    }
}

#[test]
fn a_box_over_an_unloaded_part_is_refused() {
    let parts = [
        ([14, 0, 0], pin()),
        ([15, 0, 0], Piece::Wire(0)),
        ([16, 0, 0], Piece::Wire(0)),
        ([16, 0, 1], Piece::Switch(Switch::Lever, true)),
        ([17, 0, 0], pin()),
    ];
    let mut site = Site::new();
    for (c, p) in parts {
        site.edit(c, Some(p));
    }
    site.advance(0, &[]);
    let pack = |s: &mut Site| s.capture([14, 0, 0], [17, 0, 1], 0);
    assert!(pack(&mut site).is_ok());
    site.unload_chunk([16, 0, 0], 16);
    let refused = Err(SheetError::Unloaded([16, 0, 1]));
    assert_eq!(pack(&mut site), refused);
    // 读档后还没见过那些方块，结论一样。
    let mut back = Site::load(&site.save().unwrap()).unwrap();
    back.load_chunk([0; 3], 16, &parts[..2]);
    assert_eq!(pack(&mut back), refused);
}
