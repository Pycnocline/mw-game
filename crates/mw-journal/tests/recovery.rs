//! Torn tails, corruption and crash injection.

mod common;
use common::{rec, Scratch};
use mw_journal::{Config, Journal, JournalError};
use std::fs::{self, OpenOptions};
use std::io::Write;

const CFG: Config = Config { segment_cap: 400 };

fn filled(dir: &Scratch, n: u64) {
    let mut j = Journal::open_with(dir.path(), 1, CFG).unwrap();
    for op in 1..=n {
        j.append(&rec(op, 20)).unwrap();
    }
    j.sync().unwrap();
}

fn count(dir: &Scratch) -> usize {
    Journal::open_with(dir.path(), 1, CFG)
        .unwrap()
        .scan(0)
        .collect::<Result<Vec<_>, _>>()
        .unwrap()
        .len()
}

#[test]
fn truncated_tail_is_cut_and_reported() {
    let dir = Scratch::new();
    filled(&dir, 6);
    let last = dir.segments().pop().unwrap();
    let full = fs::metadata(&last).unwrap().len();
    let f = OpenOptions::new().write(true).open(&last).unwrap();
    f.set_len(full - 3).unwrap(); // chop into the last record's body
    drop(f);
    let mut j = Journal::open_with(dir.path(), 1, CFG).unwrap();
    let (path, cut, _) = j.recovery().truncated_tail.clone().unwrap();
    assert_eq!(path, last);
    assert!(cut > 0);
    let seqs: Vec<_> = j.scan(0).map(|r| r.unwrap().seq).collect();
    assert_eq!(seqs, (1..=seqs.len() as u64).collect::<Vec<_>>());
    assert_eq!(seqs.len(), 5);
    assert_eq!(
        j.append(&rec(6, 20)).unwrap(),
        6,
        "seq reused: record 6 was never durable"
    );
    drop(j);
    assert_eq!(count(&dir), 6);
    assert_eq!(
        Journal::open_with(dir.path(), 1, CFG)
            .unwrap()
            .recovery()
            .truncated_tail,
        None
    );
}

#[test]
fn crash_injection_partial_bytes_at_every_length() {
    let dir = Scratch::new();
    filled(&dir, 3);
    let last = dir.segments().pop().unwrap();
    let good = fs::read(&last).unwrap();
    // A would-be fourth frame, torn at each possible length.
    let whole = {
        let d2 = Scratch::new();
        let mut j = Journal::open_with(d2.path(), 1, CFG).unwrap();
        for op in 1..=4 {
            j.append(&rec(op, 20)).unwrap();
        }
        let b = fs::read(d2.segments().pop().unwrap()).unwrap();
        b[good.len()..].to_vec()
    };
    for cut in 1..whole.len() {
        fs::write(&last, &good).unwrap();
        OpenOptions::new()
            .append(true)
            .open(&last)
            .unwrap()
            .write_all(&whole[..cut])
            .unwrap();
        let j = Journal::open_with(dir.path(), 1, CFG).unwrap();
        assert!(j.recovery().truncated_tail.is_some(), "cut {cut}");
        assert_eq!(j.last_seq(), 3, "cut {cut}");
        assert_eq!(
            fs::read(&last).unwrap(),
            good,
            "cut {cut}: file back to the valid prefix"
        );
    }
    // Torn tail that still has a full length but wrong crc at the very end.
    let mut torn = whole.clone();
    *torn.last_mut().unwrap() ^= 0xFF;
    OpenOptions::new()
        .append(true)
        .open(&last)
        .unwrap()
        .write_all(&torn)
        .unwrap();
    let j = Journal::open_with(dir.path(), 1, CFG).unwrap();
    assert_eq!(j.last_seq(), 3);
    assert!(j.recovery().truncated_tail.is_some());
}

#[test]
fn partial_header_of_new_segment_is_removed() {
    let dir = Scratch::new();
    filled(&dir, 3);
    let next = dir.path().join("journal").join(format!("j-{:016x}.mwj", 4));
    fs::write(&next, b"MWJ1\x01\x00").unwrap();
    let mut j = Journal::open_with(dir.path(), 1, CFG).unwrap();
    assert_eq!(
        j.recovery().removed_segment.as_deref(),
        Some(next.as_path())
    );
    assert!(!next.exists());
    assert_eq!(j.append(&rec(4, 20)).unwrap(), 4);
}

#[test]
fn corrupted_middle_record_stops_with_position() {
    let dir = Scratch::new();
    filled(&dir, 6);
    let first = dir.segments().remove(0);
    let before = fs::read(&first).unwrap();
    let mut bytes = before.clone();
    bytes[16 + 8 + 5] ^= 0x55; // inside the first record's body
    fs::write(&first, &bytes).unwrap();
    match Journal::open_with(dir.path(), 1, CFG) {
        Err(JournalError::Corrupt {
            segment, offset, ..
        }) => {
            assert_eq!(segment, first);
            assert_eq!(offset, 16);
        }
        other => panic!("expected Corrupt, got {other:?}"),
    }
    assert_eq!(fs::read(&first).unwrap(), bytes, "files are left untouched");
}

#[test]
fn damage_in_sealed_segment_tail_is_not_tolerated() {
    let dir = Scratch::new();
    filled(&dir, 6);
    assert!(dir.segments().len() > 1);
    let first = dir.segments().remove(0);
    let len = fs::metadata(&first).unwrap().len();
    OpenOptions::new()
        .write(true)
        .open(&first)
        .unwrap()
        .set_len(len - 2)
        .unwrap();
    assert!(matches!(
        Journal::open_with(dir.path(), 1, CFG),
        Err(JournalError::Corrupt { .. })
    ));
}

#[test]
fn scan_reports_corruption_then_stops() {
    let dir = Scratch::new();
    filled(&dir, 6);
    let j = Journal::open_with(dir.path(), 1, CFG).unwrap();
    let segs = j.segments().to_vec();
    let mut bytes = fs::read(&segs[1].path).unwrap();
    bytes[16 + 8 + 2] ^= 0x01; // file changes behind the open journal
    fs::write(&segs[1].path, bytes).unwrap();
    let items: Vec<_> = j.scan(0).collect();
    let ok = items.iter().take_while(|r| r.is_ok()).count();
    assert_eq!(ok as u64, segs[1].first_seq - 1);
    assert!(matches!(
        items[ok],
        Err(JournalError::Corrupt { offset: 16, .. })
    ));
    assert_eq!(items.len(), ok + 1);
}

#[test]
fn bad_magic_and_missing_segment_are_corrupt() {
    let dir = Scratch::new();
    filled(&dir, 6);
    let segs = dir.segments();
    fs::remove_file(&segs[1]).unwrap();
    assert!(
        matches!(
            Journal::open_with(dir.path(), 1, CFG),
            Err(JournalError::Corrupt { .. })
        ),
        "sequence gap"
    );
    let dir = Scratch::new();
    filled(&dir, 2);
    let s = dir.segments().remove(0);
    let mut b = fs::read(&s).unwrap();
    b[0] = b'X';
    fs::write(&s, b).unwrap();
    assert!(matches!(
        Journal::open_with(dir.path(), 1, CFG),
        Err(JournalError::Corrupt { offset: 0, .. })
    ));
}
