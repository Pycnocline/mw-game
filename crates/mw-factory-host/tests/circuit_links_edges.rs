//! 信号电路与工厂交换的边角：读数在路上时拆机器，送出还没生效时存档重开。

mod circuit_rig;

use circuit_rig::*;
use mw_circuit::Site;
use mw_mod_factory::CoverWant;

#[test]
fn a_reading_in_flight_dies_with_its_cover() {
    let mut r = Rig::open();
    r.lever_line();
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    r.run(50, 1_000);
    assert!(r.stopped());
    r.lever(true);
    // 恰在取样之后、生效之前拆掉开关件和线。
    r.run(50, 250);
    r.cover(CRUSHER, TOP, None);
    r.circuit.edit([4, 5, 8], None);
    r.run(50, 10_000);
    r.cover(CRUSHER, TOP, Some(CoverWant::Switch(1)));
    for _ in 0..20 {
        assert!(r.stopped(), "没接线，不该听到以前的读数");
        r.step(50);
    }
}

#[test]
fn reopening_right_after_placing_a_signal_does_not_delay_it() {
    let seen = |reopen: bool| {
        let mut r = Rig::open();
        r.lamp_line();
        r.fill_chest(864);
        r.run(50, 1_000);
        r.cover(CHEST, TOP, Some(CoverWant::Signal("stock")));
        r.step(1);
        if reopen {
            let bytes = r.circuit.save().unwrap();
            r.circuit = Site::load(&bytes).unwrap();
            r.factory.join_circuit(&mut r.circuit, r.now);
        }
        let levels = (0..12).map(|_| {
            r.step(50);
            r.circuit.level(LAMP)
        });
        levels.collect::<Vec<_>>()
    };
    assert_eq!(seen(true), seen(false));
    assert_eq!(seen(false)[0], 7, "864 × 15 ÷ 1728 取整");
}
