//! 指示灯：按收到的强度换颜色。

use mw_circuit::*;

#[test]
fn colour_follows_the_signal_strength() {
    for (moon, tone) in [(None, Tone::Green), (Some(3), Tone::Yellow)] {
        let mut site = Site::new();
        if let Some(moon) = moon {
            site.edit([0, 0, 0], Some(Piece::Sensor(Sensor::Moon)));
            site.sense(Senses {
                moon,
                ..Senses::default()
            });
        }
        // 先放别的颜色，推进后应换成该有的。
        site.edit([1, 0, 0], Some(Piece::Indicator(Tone::Red)));
        site.advance(0, &[]);
        let writes = site.advance(1_000, &[]).writes;
        assert_eq!(writes, vec![([1, 0, 0], Piece::Indicator(tone))]);
    }
    let mut site = Site::new();
    site.edit([0, 0, 0], Some(Piece::Switch(Switch::Lever, true)));
    site.edit([1, 0, 0], Some(Piece::Indicator(Tone::Green)));
    site.advance(0, &[]);
    let writes = site.advance(1_000, &[]).writes;
    assert_eq!(writes, vec![([1, 0, 0], Piece::Indicator(Tone::Red))]);
}
