//! Encoding, appending, scanning, rollover and reopen continuity.

mod common;
use common::{rec, Scratch};
use mw_journal::{Config, Handoff, Journal, JournalError, Kind, Record, MAX_BODY};

fn all(j: &Journal, after: u64) -> Vec<Record> {
    j.scan(after).collect::<Result<_, _>>().unwrap()
}

#[test]
fn body_roundtrip_all_kinds() {
    for (kind, handoff) in [
        (Kind::Applied, Handoff::Relic),
        (Kind::Sealed, Handoff::None),
        (Kind::Fault, Handoff::Transfer),
        (Kind::Tick, Handoff::None),
    ] {
        let r = Record {
            kind,
            handoff,
            seq: 9,
            ..rec(3, 5)
        };
        assert_eq!(Record::decode(&r.encode().unwrap()).unwrap(), r);
    }
    let empty = Record {
        pre: vec![],
        domains: vec![],
        output: vec![],
        ..rec(1, 0)
    };
    assert_eq!(Record::decode(&empty.encode().unwrap()).unwrap(), empty);
    let mut body = rec(1, 4).encode().unwrap();
    body.push(0);
    assert!(Record::decode(&body).is_err(), "trailing bytes");
    assert!(Record::decode(&body[..10]).is_err(), "short body");
}

#[test]
fn append_scan_after() {
    let dir = Scratch::new();
    let mut j = Journal::open(dir.path(), 5).unwrap();
    for op in 1..=10 {
        assert_eq!(j.append(&rec(op, 8)).unwrap(), op);
    }
    j.sync().unwrap();
    let got = all(&j, 0);
    assert_eq!(got.len(), 10);
    assert!(got
        .iter()
        .enumerate()
        .all(|(i, r)| r.seq == i as u64 + 1 && r.op == r.seq));
    assert_eq!(
        got[3],
        Record {
            seq: 4,
            ..rec(4, 8)
        }
    );
    assert_eq!(
        all(&j, 7).iter().map(|r| r.seq).collect::<Vec<_>>(),
        [8, 9, 10]
    );
    assert!(all(&j, 10).is_empty());
    assert_eq!(
        dir.segments()[0].file_name().unwrap(),
        "j-0000000000000001.mwj"
    );
}

#[test]
fn rollover_names_and_scan_across_segments() {
    let dir = Scratch::new();
    let cfg = Config { segment_cap: 200 };
    let mut j = Journal::open_with(dir.path(), 1, cfg).unwrap();
    for op in 1..=12 {
        j.append(&rec(op, 20)).unwrap();
    }
    let segs = j.segments().to_vec();
    assert!(segs.len() >= 4, "{segs:?}");
    for w in segs.windows(2) {
        assert_eq!(w[0].last_seq.unwrap() + 1, w[1].first_seq);
    }
    for s in &segs {
        assert!(s
            .path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .contains(&format!("{:016x}", s.first_seq)));
    }
    assert_eq!(all(&j, 0).len(), 12);
    let from = segs[2].first_seq;
    assert_eq!(all(&j, from - 1)[0].seq, from);
}

#[test]
fn seq_continues_after_reopen() {
    let dir = Scratch::new();
    let cfg = Config { segment_cap: 300 };
    {
        let mut j = Journal::open_with(dir.path(), 2, cfg).unwrap();
        for op in 1..=7 {
            j.append(&rec(op, 30)).unwrap();
        }
    }
    let mut j = Journal::open_with(dir.path(), 2, cfg).unwrap();
    assert_eq!((j.next_seq(), j.last_seq()), (8, 7));
    assert_eq!(*j.recovery(), Default::default());
    assert_eq!(j.append(&rec(8, 30)).unwrap(), 8);
    assert_eq!(all(&j, 0).len(), 8);
    assert!(matches!(
        Journal::open(dir.path(), 3),
        Err(JournalError::InstanceMismatch {
            expected: 3,
            found: 2,
            ..
        })
    ));
}

#[test]
fn body_cap_rejected_nothing_written() {
    let dir = Scratch::new();
    let mut j = Journal::open(dir.path(), 1).unwrap();
    let big = Record {
        output: vec![0; MAX_BODY],
        ..rec(1, 0)
    };
    assert!(matches!(
        j.append(&big),
        Err(JournalError::BodyTooLarge { .. })
    ));
    assert_eq!(j.next_seq(), 1);
    assert!(dir.segments().is_empty());
    // a body of exactly MAX_BODY bytes is accepted; find its payload size by probing
    let mut n = MAX_BODY - 1000;
    while (Record {
        output: vec![0; n],
        ..rec(1, 0)
    })
    .encode()
    .is_ok()
    {
        n += 1;
    }
    let ok = Record {
        output: vec![0; n - 1],
        ..rec(1, 0)
    };
    assert_eq!(ok.encode().unwrap().len(), MAX_BODY);
    assert_eq!(j.append(&ok).unwrap(), 1);
    assert_eq!(all(&j, 0)[0].output.len(), n - 1);
}

#[test]
fn retention_lists_only_sealed_old_segments() {
    let dir = Scratch::new();
    let mut j = Journal::open_with(dir.path(), 1, Config { segment_cap: 200 }).unwrap();
    for op in 1..=12 {
        j.append(&rec(op, 20)).unwrap();
    }
    let n = j.segments().len();
    assert!(j.prunable(0).is_empty());
    let all_sealed = j.prunable(u64::MAX);
    assert_eq!(all_sealed.len(), n - 1, "active segment is never prunable");
    let upto = j.segments()[1].last_seq.unwrap();
    let some = j.prunable(upto);
    assert_eq!(some.len(), 2);
    j.prune(&some).unwrap();
    assert!(!some[0].path.exists());
    assert_eq!(j.segments().len(), n - 2);
    assert!(matches!(
        j.prune(&all_sealed),
        Err(JournalError::NotPrunable(_))
    ));
    drop(j);
    let j = Journal::open_with(dir.path(), 1, Config { segment_cap: 200 }).unwrap();
    assert_eq!(all(&j, 0)[0].seq, upto + 1);
    assert_eq!(j.last_seq(), 12);
}
