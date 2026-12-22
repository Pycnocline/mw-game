//! 贴在机器和箱子上的信号件、开关件接信号电路。预期手算：强度 = 现量 × 15 ÷ 容量向下取整。

mod circuit_rig;

use circuit_rig::*;
use mw_circuit::{Gate, Look, Piece, Site, LINK_MS};
use mw_mod_factory::CoverWant;

#[test]
fn a_lever_on_a_wire_runs_and_stops_the_machine() {
    let mut r = Rig::open();
    r.lever_line();
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.run(50, 1_000);
    assert!(r.stopped());
    r.lever(true);
    r.run(50, 1_000);
    assert!(!r.stopped());
    // 同格的信号件管不着接了线的开关件。
    r.cover(CRUSHER, 3, Some(CoverWant::Signal("working")));
    r.lever(false);
    r.run(50, 1_000);
    assert_eq!(r.factory.industry.signal_at(CRUSHER), 0);
    assert!(r.stopped());
    // 剪断最后一格线，开关件回头看同格的信号件（现在是 0），仍然停着；取下就转。
    r.circuit.edit([4, 5, 8], None);
    r.run(50, 1_000);
    assert!(r.stopped());
    r.cover(CRUSHER, TOP, None);
    r.run(50, 1_000);
    assert!(!r.stopped());
}

#[test]
fn a_reset_switch_cover_hears_the_wire_again() {
    let mut r = Rig::open();
    r.lever_line();
    r.lever(true);
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.run(50, 1_000);
    assert!(!r.stopped());
    // 两拍之间取下又贴回，或只改阈值，电路那边没有任何变化。
    r.cover(CRUSHER, TOP, None);
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(15)));
    r.run(50, 1_000);
    assert!(!r.stopped());
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(8)));
    r.run(50, 1_000);
    assert!(!r.stopped());
}

#[test]
fn a_chest_signal_reaches_the_wire_on_its_own_face_only() {
    let mut r = Rig::open();
    r.lamp_line();
    r.fill_chest(864);
    r.cover(CHEST, 3, Some(CoverWant::Signal("stock")));
    r.run(50, 1_000);
    assert_eq!(r.circuit.level([5, 5, 8]), 0, "贴在底面，不从顶面出去");
    r.cover(CHEST, 3, None);
    r.cover(CHEST, TOP, Some(CoverWant::Signal("stock")));
    r.run(50, 1_000);
    // 864 × 15 ÷ 1728 = 7.5。
    assert_eq!(r.circuit.level([5, 5, 8]), 7);
    assert_eq!(r.circuit.level(LAMP), 7);
    r.cover(CHEST, TOP, None);
    r.run(50, 1_000);
    assert_eq!(r.circuit.level([5, 5, 8]), 0);
    assert!(r.circuit.port_cells().is_empty());
}

/// 自振电路按 0.9 秒一周期开关粉碎机，粉碎机的运转信号再点灯。
fn clockwork(step: u64, factory_first: bool) -> (Vec<u8>, (u32, Vec<u64>), u8) {
    let mut r = Rig::open();
    r.factory_first = factory_first;
    let gate = |g, front| Piece::Gate(g, Look::Off, front);
    r.part([3, 5, 11], gate(Gate::Inverter, 3));
    r.part([3, 5, 13], gate(Gate::Delay(8), 1));
    for z in 11..=13 {
        r.part([2, 5, z], Piece::Wire(0));
    }
    for z in 8..=13 {
        r.part([4, 5, z], Piece::Wire(0));
    }
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.cover(CRUSHER, 3, Some(CoverWant::Signal("working")));
    r.part([4, 3, 8], Piece::Wire(2));
    r.part([4, 2, 8], Piece::Lamp(Look::Off));
    r.run(step, 20_000);
    let work = r.work();
    let level = r.factory.industry.signal_at(CRUSHER);
    (r.circuit.save().unwrap(), work, level)
}

#[test]
fn the_result_does_not_depend_on_step_length_or_who_goes_first() {
    let want = clockwork(50, false);
    // 一直接通和一直断开都不会得到这个产量。
    assert!(want.1 .0 > 0, "{want:?}");
    for step in [10, 50, LINK_MS] {
        for factory_first in [false, true] {
            let got = clockwork(step, factory_first);
            assert_eq!(got, want, "步长 {step}，先工厂 {factory_first}");
        }
    }
}

#[test]
fn rejoining_after_a_reload_keeps_the_machine_as_it_was() {
    let mut r = Rig::open();
    r.lever_line();
    r.lever(true);
    r.lamp_line();
    r.fill_chest(864);
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.cover(CHEST, TOP, Some(CoverWant::Signal("stock")));
    r.run(50, 1_000);
    let bytes = r.circuit.save().unwrap();
    r.circuit = Site::load(&bytes).unwrap();
    // 存档里多出一个端口：那一格的面件已经没了。
    r.circuit.set_port([9, 9, 9], 1, 0);
    r.factory.join_circuit(&mut r.circuit, r.now);
    for _ in 0..20 {
        r.step(50);
        assert!(!r.stopped());
        assert_eq!(r.circuit.level(LAMP), 7);
    }
    assert_eq!(r.circuit.port_cells(), [[4, 4, 8], [5, 4, 8]]);
}
