//! 在途货查询（`MWG1`）的请求与回复编码。

use crate::authority::cargo_query::{request_bytes, MAX_MARKS};
use crate::authority::{decode_marks, encode_marks};
use mw_factory_host::CargoMark;

fn mark(i: i32) -> CargoMark {
    CargoMark {
        cell: [i, 1, -i],
        from: (i % 2 == 0).then_some([i - 1, 1, -i]),
        to: (i % 3 != 0).then_some([i + 1, 1, -i]),
        permille: 400,
        rate: 1000,
        count: 4,
        color: 0xe8c547,
    }
}

#[test]
fn marks_round_trip_with_every_flag_combination() {
    let marks: Vec<_> = (0..6).map(mark).collect();
    assert_eq!(decode_marks(&encode_marks(&marks).unwrap()).unwrap(), marks);
    assert_eq!(decode_marks(&encode_marks(&[]).unwrap()).unwrap(), []);
}

#[test]
fn damaged_replies_are_rejected() {
    let good = encode_marks(&[mark(1), mark(2)]).unwrap();
    assert!(decode_marks(&good[..good.len() - 1]).is_err(), "截断");
    let mut extra = good.clone();
    extra.push(0);
    assert!(decode_marks(&extra).is_err(), "多余字节");
    let mut flags = encode_marks(&[mark(1)]).unwrap();
    flags[4 + 12] = 9;
    assert!(decode_marks(&flags).is_err(), "未知标志");
    let too_many = ((MAX_MARKS + 1) as u32).to_le_bytes();
    assert!(decode_marks(&too_many).is_err(), "数量超限");
    let many: Vec<_> = (0..MAX_MARKS as i32 + 1).map(mark).collect();
    assert!(encode_marks(&many).is_err());
}

#[test]
fn the_cargo_request_carries_the_ticket_and_the_centre() {
    let ticket = [9u8; 32];
    let req = request_bytes(&ticket, [5, -6, 7]);
    assert_eq!(&req[..4], b"MWG1");
    assert_eq!(crate::serve::ticket_of(&req), Some(ticket));
    assert_eq!(req.len(), 4 + 32 + 12);
    assert_eq!(crate::session_tcp::lane_of(&req), 0, "小请求走小通道");
}
