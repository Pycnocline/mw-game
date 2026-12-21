//! 请求箱：排队、认领答复、存档往返。手算期望：
//! 先排读(编号0)与写(编号1)，pending 有 2 条；用 `0 base:stone base:air` 认领读，剩 1 条；
//! 用 `1 1` 认领写得成功；重复认领报错；存档往返后与原箱相等；排满 16 条后第 17 条报错。

use mw_runtime::sites::world_link::{Outbox, WorldRequest, MAX_PENDING};

#[test]
fn claim_replies_and_reject_bad_ones() {
    let mut o = Outbox::default();
    assert_eq!(o.read(vec![[0, -1, 0], [1, 0, 0]]).unwrap(), 0);
    assert_eq!(
        o.write([0, 1, 0], "base:brick", Some("base:air")).unwrap(),
        1
    );
    assert_eq!(o.pending().len(), 2);
    assert!(
        o.take_read(&["0", "base:stone"]).is_err(),
        "个数不符不动请求"
    );
    assert!(o.take_write(&["0", "1"]).is_err(), "编号 0 是读请求");
    let (offsets, names) = o.take_read(&["0", "base:stone", "base:air"]).unwrap();
    assert_eq!(offsets, vec![[0, -1, 0], [1, 0, 0]]);
    assert_eq!(names, ["base:stone", "base:air"]);
    let (req, ok) = o.take_write(&["1", "1"]).unwrap();
    assert!(ok && matches!(req, WorldRequest::Write { id: 1, .. }));
    assert!(o.take_write(&["1", "1"]).is_err());
    assert!(o.pending().is_empty());
}

#[test]
fn round_trips_and_caps() {
    let mut o = Outbox::default();
    o.read(vec![[1, 2, 3]]).unwrap();
    o.write([0, 0, 1], "base:brick", None).unwrap();
    let mut bytes = Vec::new();
    o.encode_into(&mut bytes);
    let mut rest = bytes.as_slice();
    assert_eq!(Outbox::decode_from(&mut rest).unwrap(), o);
    assert!(rest.is_empty());
    assert!(o.write([0, 0, 0], "bad id", None).is_err());
    assert!(o.read(vec![]).is_err());
    let mut full = Outbox::default();
    for _ in 0..MAX_PENDING {
        full.read(vec![[0, 0, 0]]).unwrap();
    }
    assert!(full.read(vec![[0, 0, 0]]).is_err());
}
