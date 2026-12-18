//! Saving tags and looks (design: saved with the world).

use mw_logistics::tag::TagMap;
use mw_logistics::tag_codec::{decode_looks, decode_tags, encode_looks, encode_tags};
use mw_logistics::tag_look::{TagLook, TagLooks};
use mw_world::BlockPos;

fn sample_tags() -> TagMap {
    let mut m = TagMap::default();
    m.set(BlockPos::new(3, -64, 9), 12);
    m.set(BlockPos::new(-1, 70, 0), 40);
    m.set(BlockPos::new(3, 65, 9), 12);
    m
}

fn sample_looks() -> TagLooks {
    let mut t = TagLooks::default();
    t.set(
        12,
        TagLook {
            name: "铁线".into(),
            icon: Some(3),
            color: Some(5),
        },
    )
    .unwrap();
    t.set(
        40,
        TagLook {
            name: String::new(),
            icon: None,
            color: Some(0),
        },
    )
    .unwrap();
    t
}

#[test]
fn tags_round_trip_and_bytes_are_stable() {
    let tags = sample_tags();
    let bytes = encode_tags(&tags);
    assert_eq!(decode_tags(&bytes).unwrap(), tags);
    let mut again = TagMap::default();
    again.set(BlockPos::new(3, 65, 9), 12);
    again.set(BlockPos::new(3, -64, 9), 12);
    again.set(BlockPos::new(-1, 70, 0), 40);
    assert_eq!(encode_tags(&again), bytes);
}

#[test]
fn looks_round_trip() {
    let looks = sample_looks();
    let back = decode_looks(&encode_looks(&looks)).unwrap();
    assert_eq!(back.get(12), looks.get(12));
    assert_eq!(back.get(40), looks.get(40));
    assert_eq!(back.entries().count(), 2);
}

#[test]
fn empty_tables_round_trip() {
    assert_eq!(
        decode_tags(&encode_tags(&TagMap::default())).unwrap(),
        TagMap::default()
    );
    assert_eq!(
        decode_looks(&encode_looks(&TagLooks::default()))
            .unwrap()
            .entries()
            .count(),
        0
    );
}

#[test]
fn every_truncation_fails_without_panicking() {
    let t = encode_tags(&sample_tags());
    for cut in 0..t.len() {
        assert!(decode_tags(&t[..cut]).is_err(), "cut {cut}");
    }
    let l = encode_looks(&sample_looks());
    for cut in 0..l.len() {
        assert!(decode_looks(&l[..cut]).is_err(), "cut {cut}");
    }
}

#[test]
fn bad_input_is_refused() {
    let mut v = encode_tags(&sample_tags());
    v[0] = 9;
    assert!(decode_tags(&v).unwrap_err().contains("版本"));
    let mut extra = encode_tags(&sample_tags());
    extra.push(0);
    assert!(decode_tags(&extra).is_err());
    // tag 0 stored
    let mut zero = vec![1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0];
    assert!(decode_tags(&zero).is_err());
    zero.clear();
    assert!(decode_tags(&zero).is_err());
    // look: tag 7, name length 2 with invalid UTF-8
    let bad = vec![1, 1, 0, 0, 0, 7, 0, 2, 0xff, 0xfe, 0, 0];
    assert!(decode_looks(&bad).is_err());
    // look: name of 25 characters
    let mut long = vec![1, 1, 0, 0, 0, 7, 0, 25];
    long.extend(std::iter::repeat_n(b'a', 25));
    long.extend([0, 0]);
    assert!(decode_looks(&long).unwrap_err().contains("过长"));
}
