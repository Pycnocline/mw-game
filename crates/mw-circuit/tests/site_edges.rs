//! 边角情况：门跨区块、写入失败、改设置、一步内拆了又放、无人看着的维度、坏存档。

use mw_circuit::*;
use std::collections::BTreeMap;

const LEVER: Piece = Piece::Switch(Switch::Lever, false);
const LEVER_ON: Piece = Piece::Switch(Switch::Lever, true);
const LAMP: Piece = Piece::Lamp(Look::Off);
const LAMP_ON: Piece = Piece::Lamp(Look::On);

fn door(upper: bool, open: bool) -> Piece {
    Piece::Door { upper, open }
}

/// 推进到 `now` 并把写入报回去。
fn advance(site: &mut Site, blocks: &mut BTreeMap<Cell, Piece>, now: u64) {
    for (cell, piece) in site.advance(now, &[]).writes {
        blocks.insert(cell, piece);
        site.edit(cell, Some(piece));
    }
}

fn place(site: &mut Site, blocks: &mut BTreeMap<Cell, Piece>, cell: Cell, piece: Piece) {
    blocks.insert(cell, piece);
    site.edit(cell, Some(piece));
}

/// 拉杆紧挨着一扇门，门的下半在 y=31，上半在 y=32。
fn door_at_border() -> (Site, BTreeMap<Cell, Piece>) {
    let (mut site, mut blocks) = (Site::new(), BTreeMap::new());
    site.advance(0, &[]);
    place(&mut site, &mut blocks, [0, 31, 0], LEVER);
    place(&mut site, &mut blocks, [1, 31, 0], door(false, false));
    place(&mut site, &mut blocks, [1, 32, 0], door(true, false));
    advance(&mut site, &mut blocks, 500);
    (site, blocks)
}

#[test]
fn a_door_across_a_chunk_border_closes_up_when_the_other_half_returns() {
    let (mut site, mut blocks) = door_at_border();
    site.unload_chunk([0, 32, 0], 32);
    place(&mut site, &mut blocks, [0, 31, 0], LEVER_ON);
    advance(&mut site, &mut blocks, 1000);
    assert_eq!(blocks[&[1, 31, 0]], door(false, true));
    assert_eq!(blocks[&[1, 32, 0]], door(true, false), "没载入的半扇不能写");
    site.load_chunk([0, 32, 0], 32, &[([1, 32, 0], door(true, false))]);
    advance(&mut site, &mut blocks, 1500);
    assert_eq!(blocks[&[1, 32, 0]], door(true, true));
}

#[test]
fn a_door_that_failed_to_move_is_tried_again_even_after_a_reload() {
    for reload in [false, true] {
        let (mut site, mut blocks) = door_at_border();
        place(&mut site, &mut blocks, [0, 31, 0], LEVER_ON);
        let failed = site.advance(1000, &[]).writes;
        assert_eq!(failed.len(), 2);
        site.recheck(failed.into_iter().map(|w| w.0));
        if reload {
            site = Site::load(&site.save().unwrap()).unwrap();
            for y in [0, 32] {
                let here: Vec<_> = blocks
                    .iter()
                    .filter(|(c, _)| c[1] / 32 * 32 == y)
                    .map(|(&c, &p)| (c, p))
                    .collect();
                site.load_chunk([0, y, 0], 32, &here);
            }
        }
        advance(&mut site, &mut blocks, 1500);
        assert_eq!(blocks[&[1, 31, 0]], door(false, true));
        assert_eq!(blocks[&[1, 32, 0]], door(true, true));
        // 之后仍可以用手关上，不会被反复拉开。
        place(&mut site, &mut blocks, [1, 31, 0], door(false, false));
        place(&mut site, &mut blocks, [1, 32, 0], door(true, false));
        advance(&mut site, &mut blocks, 3000);
        assert_eq!(blocks[&[1, 31, 0]], door(false, false));
    }
}

#[test]
fn a_gate_switched_while_flickering_does_not_keep_the_busy_look() {
    let not = Piece::parse("base:signal_inverter").unwrap();
    let and = Piece::parse("base:signal_gate").unwrap();
    for offset in 0..10 {
        let (mut site, mut blocks) = (Site::new(), BTreeMap::new());
        site.advance(0, &[]);
        // 反相元件自振，输出一圈绕回正面，再从两侧送进逻辑元件。
        place(&mut site, &mut blocks, [0, 0, 0], not);
        let wire = Piece::Wire(0);
        for c in [[0, 0, 1], [1, 0, 1], [1, 0, 0], [1, 0, -1], [0, 0, -1]] {
            place(&mut site, &mut blocks, c, wire);
        }
        for c in [[2, 0, 0], [2, 0, 1], [2, 0, 2], [3, 0, 2], [4, 0, 2]] {
            place(&mut site, &mut blocks, c, wire);
        }
        for c in [[4, 0, 1], [4, 0, 0]] {
            place(&mut site, &mut blocks, c, wire);
        }
        place(&mut site, &mut blocks, [3, 0, 0], and);
        let mut now = 0;
        while now < 2000 + offset * 50 {
            now += 50;
            advance(&mut site, &mut blocks, now);
        }
        let seen = blocks[&[3, 0, 0]];
        assert!(
            matches!(seen, Piece::Gate(_, Look::Busy, _)),
            "先要在闪：{seen:?}"
        );
        place(&mut site, &mut blocks, [3, 0, 0], activate(seen).unwrap());
        while now < 5000 {
            now += 50;
            advance(&mut site, &mut blocks, now);
        }
        let seen = blocks[&[3, 0, 0]];
        assert!(
            matches!(seen, Piece::Gate(_, Look::Off, _)),
            "错开 {offset} 步：{seen:?}"
        );
    }
}

#[test]
fn a_lamp_replaced_within_one_step_lights_again() {
    let (mut site, mut blocks) = (Site::new(), BTreeMap::new());
    site.advance(0, &[]);
    place(&mut site, &mut blocks, [0; 3], LEVER_ON);
    place(&mut site, &mut blocks, [1, 0, 0], LAMP);
    advance(&mut site, &mut blocks, 500);
    assert_eq!(blocks[&[1, 0, 0]], LAMP_ON);
    site.edit([1, 0, 0], None);
    place(&mut site, &mut blocks, [1, 0, 0], LAMP);
    advance(&mut site, &mut blocks, 1000);
    assert_eq!(blocks[&[1, 0, 0]], LAMP_ON);
}

#[test]
fn a_flickering_lamp_replaced_within_one_step_looks_busy_again() {
    let not = Piece::parse("base:signal_inverter").unwrap();
    for offset in 0..10 {
        let (mut site, mut blocks) = (Site::new(), BTreeMap::new());
        site.advance(0, &[]);
        place(&mut site, &mut blocks, [0, 0, 0], not);
        for c in [[0, 0, 1], [1, 0, 1], [1, 0, 0], [1, 0, -1], [0, 0, -1]] {
            place(&mut site, &mut blocks, c, Piece::Wire(0));
        }
        place(&mut site, &mut blocks, [2, 0, 0], LAMP);
        let mut now = 0;
        let mut run = |site: &mut Site, blocks: &mut _, steps: u64| {
            for _ in 0..steps {
                now += STEP_MS;
                advance(site, blocks, now);
            }
        };
        run(&mut site, &mut blocks, 40 + offset);
        assert_eq!(blocks[&[2, 0, 0]], Piece::Lamp(Look::Busy));
        site.edit([2, 0, 0], None);
        place(&mut site, &mut blocks, [2, 0, 0], LAMP);
        run(&mut site, &mut blocks, 20);
        assert_eq!(
            blocks[&[2, 0, 0]],
            Piece::Lamp(Look::Busy),
            "错开 {offset} 步"
        );
    }
}

#[test]
fn a_replaced_latch_starts_over_whether_or_not_a_chunk_loads_in_between() {
    let latch = Piece::parse("base:signal_latch").unwrap();
    for load in [false, true] {
        let (mut site, mut blocks) = (Site::new(), BTreeMap::new());
        site.advance(0, &[]);
        // 正面朝北：拉杆在北边一拉就置位。
        place(&mut site, &mut blocks, [0, 0, -1], LEVER_ON);
        place(&mut site, &mut blocks, [0; 3], latch);
        advance(&mut site, &mut blocks, 500);
        place(&mut site, &mut blocks, [0, 0, -1], LEVER);
        advance(&mut site, &mut blocks, 1000);
        assert_eq!(site.level([0; 3]), 15);
        site.edit([0; 3], None);
        if load {
            site.load_chunk([64, 0, 0], 32, &[]);
        }
        site.edit([0; 3], Some(latch));
        advance(&mut site, &mut blocks, 1500);
        assert_eq!(site.level([0; 3]), 0);
    }
}

#[test]
fn a_button_pressed_before_the_first_advance_still_holds() {
    for start in [0, 50, 100_000] {
        let mut site = Site::new();
        site.edit([0; 3], Some(Piece::Switch(Switch::Button, true)));
        let on = (0..100)
            .filter(|i| {
                site.advance(start + i * STEP_MS, &[]);
                *i > 0 && site.level([0; 3]) > 0
            })
            .count();
        assert_eq!(on as u64, BUTTON_STEPS);
    }
}

#[test]
fn a_button_holds_for_its_full_time() {
    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit([0; 3], Some(Piece::Switch(Switch::Button, false)));
    site.advance(50, &[]);
    site.edit([0; 3], Some(Piece::Switch(Switch::Button, true)));
    let on = (2..100)
        .filter(|i| {
            site.advance(i * STEP_MS, &[]);
            site.level([0; 3]) > 0
        })
        .count();
    assert_eq!(on as u64, BUTTON_STEPS);
}

#[test]
fn an_unseen_dimension_runs_without_writes_and_catches_up_its_looks() {
    let (mut site, mut blocks) = (Site::new(), BTreeMap::new());
    site.advance(0, &[]);
    place(&mut site, &mut blocks, [0; 3], LEVER_ON);
    place(&mut site, &mut blocks, [1, 0, 0], LAMP);
    assert!(site.advance_unseen(10_000).signals.is_empty());
    assert_eq!(site.level([1, 0, 0]), 15);
    assert_eq!(blocks[&[1, 0, 0]], LAMP);
    advance(&mut site, &mut blocks, 10_500);
    assert_eq!(blocks[&[1, 0, 0]], LAMP_ON);
}

#[test]
fn time_running_backwards_does_not_freeze_the_circuit() {
    let (mut site, mut blocks) = (Site::new(), BTreeMap::new());
    site.advance(1_000_000, &[]);
    place(&mut site, &mut blocks, [0; 3], LEVER_ON);
    place(&mut site, &mut blocks, [1, 0, 0], LAMP);
    advance(&mut site, &mut blocks, 100);
    advance(&mut site, &mut blocks, 600);
    assert_eq!(blocks[&[1, 0, 0]], LAMP_ON);
}

#[test]
fn a_save_with_an_impossible_clock_is_refused() {
    let mut site = Site::new();
    site.advance(0, &[]);
    site.edit([0; 3], Some(LEVER));
    site.advance(50, &[]);
    let mut bytes = site.save().unwrap();
    // 版本号之后的八个字节是已推进的步数。
    bytes[1..9].fill(0xff);
    assert!(Site::load(&bytes).is_err());
}

#[test]
fn a_save_from_before_ports_still_opens() {
    let mut site = Site::new();
    site.edit([0, 0, 0], Some(Piece::Switch(Switch::Lever, true)));
    site.edit([1, 0, 0], Some(Piece::Wire(0)));
    site.advance(0, &[]);
    site.advance(500, &[]);
    let mut old = site.save().unwrap();
    // 第 1 版：外层与核心的版本号都是 1，末尾没有“还没生效的输出”、图纸和芯片三张空表。
    old.truncate(old.len() - 3 * 4);
    old[0] = 1;
    let core = 1 + 8 + 3 * 4 + 4;
    assert_eq!(old[core], 2);
    old[core] = 1;
    let mut back = Site::load(&old).unwrap();
    assert_eq!(back.level([1, 0, 0]), 15);
    assert_eq!(back.save(), site.save());
}
