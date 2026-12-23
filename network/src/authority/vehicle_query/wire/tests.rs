//! 驾驶提示的编解码。
use super::*;

#[test]
fn the_gauge_survives_the_round_trip() {
    for power in [None, Some(0), Some(100)] {
        for bits in 0..8u8 {
            let gauge = Gauge {
                loads: bits & 1 != 0,
                unloads: bits & 2 != 0,
                plugged: bits & 4 != 0,
                power,
            };
            let frame = VehicleFrame {
                driving: Some(3),
                gauge,
                ..VehicleFrame::default()
            };
            assert_eq!(decode_frame(&encode_frame(&frame)).unwrap(), frame);
        }
    }
    let gauge = Gauge {
        power: Some(101),
        ..Gauge::default()
    };
    let odd = VehicleFrame {
        gauge,
        ..VehicleFrame::default()
    };
    assert!(decode_frame(&encode_frame(&odd)).is_err());
}
