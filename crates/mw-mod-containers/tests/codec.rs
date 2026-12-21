//! `chests` v4 字节兼容：期望字节在测试里按文档约定独立拼出，不调用客户端实现。

mod common;

use common::*;
use mw_mod_containers::Containers;

fn text(out: &mut Vec<u8>, s: &str) {
    out.extend((s.len() as u16).to_le_bytes());
    out.extend(s.as_bytes());
}

/// 按文档第 2 节拼出两个箱子的期望字节，坐标故意逆序，要求输出按坐标升序。
fn expected() -> Vec<u8> {
    let mut b = vec![4u8];
    b.extend(2u32.to_le_bytes());
    for (pos, slots) in [([-1i32, 0, 5], 3u32), ([1, 2, 3], 2)] {
        for v in pos {
            b.extend(v.to_le_bytes());
        }
        b.extend(slots.to_le_bytes());
        b.extend(0u32.to_le_bytes()); // 每格容量覆盖值：没有
        if pos == [-1, 0, 5] {
            text(&mut b, "stone");
            b.extend(2u32.to_le_bytes()); // 数量
            b.extend(0u32.to_le_bytes()); // 无数据
            text(&mut b, "");
            text(&mut b, "");
        } else {
            text(&mut b, "pick");
            b.extend(1u32.to_le_bytes());
            b.extend(2u32.to_le_bytes()); // 两个数据项，键升序
            text(&mut b, "a");
            b.extend(0u32.to_le_bytes()); // 含空字节值的键仍存在
            text(&mut b, "tool.wear");
            b.extend(2u32.to_le_bytes());
            b.extend([7, 0]);
            text(&mut b, "");
        }
    }
    b
}

fn build() -> Containers {
    use mw_mod_containers::{Dir, Intent, Kind};
    let mut c = Containers::new(items());
    let pos_a = [1, 2, 3];
    let pos_b = [-1, 0, 5];
    run(
        &mut c,
        &Intent::Create {
            pos: pos_a,
            kind: Kind::Chest,
            slots: 2,
        },
    )
    .unwrap();
    run(
        &mut c,
        &Intent::Create {
            pos: pos_b,
            kind: Kind::Relic,
            slots: 3,
        },
    )
    .unwrap();
    let key = mw_runtime::action::ResKey::new(
        "pick",
        vec![("tool.wear".into(), vec![7, 0]), ("a".into(), vec![])],
    );
    let give = |pos, key, count| Intent::Transfer {
        pos,
        slot: 0,
        count,
        dir: Dir::FromPlayer,
        key,
        expect: None,
    };
    run(&mut c, &give(pos_a, key, 1)).unwrap();
    run(&mut c, &give(pos_b, plain("stone"), 2)).unwrap();
    c
}

#[test]
fn encode_matches_independently_built_v3_bytes() {
    assert_eq!(build().encode().unwrap(), expected());
}

#[test]
fn decode_of_expected_bytes_reencodes_identically_in_another_registry() {
    let c = Containers::decode(&expected(), items()).unwrap();
    assert_eq!(c.len(), 2);
    assert_eq!(c.encode().unwrap(), expected());
    let chest = c.get([1, 2, 3]).unwrap();
    let key = chest.keyed()[0].clone().unwrap().0;
    assert_eq!(key.data[0], ("a".to_string(), vec![]));
    assert_eq!(key.data[1], ("tool.wear".to_string(), vec![7, 0]));
}

#[test]
fn decode_rejects_bad_input() {
    let good = expected();
    for end in 0..good.len() {
        assert!(
            Containers::decode(&good[..end], items()).is_err(),
            "截到 {end}"
        );
    }
    let mut extra = good.clone();
    extra.push(0);
    assert!(Containers::decode(&extra, items()).is_err());
    let mut v2 = good.clone();
    v2[0] = 2;
    assert!(Containers::decode(&v2, items()).is_err());
    let mut dup = vec![4u8];
    dup.extend(2u32.to_le_bytes());
    for _ in 0..2 {
        for v in [0i32, 0, 0] {
            dup.extend(v.to_le_bytes());
        }
        dup.extend(1u32.to_le_bytes());
        dup.extend(0u32.to_le_bytes());
        text(&mut dup, "");
    }
    assert!(Containers::decode(&dup, items()).is_err());
    let mut unknown = vec![4u8];
    unknown.extend(1u32.to_le_bytes());
    unknown.extend([0u8; 12]);
    unknown.extend(1u32.to_le_bytes());
    unknown.extend(0u32.to_le_bytes());
    text(&mut unknown, "no_such");
    unknown.extend(1u32.to_le_bytes());
    unknown.extend(0u32.to_le_bytes());
    assert!(Containers::decode(&unknown, items()).is_err());
}
