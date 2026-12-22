use super::*;

fn sample() -> Capture {
    let record = |start, end, kind, arg| Record {
        start,
        end,
        site: 1,
        kind,
        arg,
    };
    let site = |name: &str, line| SiteInfo {
        name: name.into(),
        file: "a.rs".into(),
        line,
    };
    Capture {
        meta: vec![("版本".into(), "x".into())],
        sites: vec![site("甲", 1), site("乙", 700)],
        threads: vec![
            Thread {
                name: "main".into(),
                records: vec![
                    record(10, 20, Kind::Zone, 0),
                    // 虚拟轨道补写时，后一条可以更早结束。
                    record(5, 8, Kind::Plot, 1.5f64.to_bits()),
                    record(u64::MAX - 1, u64::MAX, Kind::Frame, u64::MAX),
                ],
            },
            Thread {
                name: String::new(),
                records: Vec::new(),
            },
        ],
    }
}

#[test]
fn round_trips() {
    let c = sample();
    assert_eq!(Capture::decode(&c.encode()), Ok(c));
}

#[test]
fn rejects_other_files_and_versions() {
    assert_eq!(Capture::decode(b"hello"), Err(DecodeError::NotACapture));
    let mut bytes = sample().encode();
    bytes[8] = 9;
    assert_eq!(Capture::decode(&bytes), Err(DecodeError::Version(9)));
}

#[test]
fn every_truncation_is_an_error() {
    let bytes = sample().encode();
    for n in 0..bytes.len() {
        assert!(Capture::decode(&bytes[..n]).is_err(), "截到 {n} 字节");
    }
}

#[test]
fn damaged_bytes_never_panic_and_never_point_outside() {
    let bytes = sample().encode();
    for i in 0..bytes.len() {
        for v in 0..=255 {
            let mut bad = bytes.clone();
            bad[i] = v;
            let Ok(c) = Capture::decode(&bad) else {
                continue;
            };
            let all = c.threads.iter().flat_map(|t| &t.records);
            for r in all {
                assert!((r.site as usize) < c.sites.len() && r.start <= r.end);
            }
        }
    }
}

#[test]
fn a_huge_count_is_refused_before_allocating() {
    let mut bytes = MAGIC.to_vec();
    put(&mut bytes, VERSION);
    put(&mut bytes, u64::from(u32::MAX));
    assert_eq!(Capture::decode(&bytes), Err(DecodeError::Corrupt));
}
