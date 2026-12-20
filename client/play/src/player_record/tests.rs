use super::*;

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-prec-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn record_round_trips_and_rejects_damage() {
    let rec = PlayerRecord {
        player: Some("{\"a\":1}".into()),
        vitals: None,
        diet: Some("档".into()),
    };
    let bytes = rec.encode();
    assert_eq!(PlayerRecord::decode(&bytes).unwrap(), rec);
    for cut in 0..bytes.len() {
        assert!(PlayerRecord::decode(&bytes[..cut]).is_err(), "{cut}");
    }
    let mut more = bytes.clone();
    more.push(0);
    assert!(PlayerRecord::decode(&more).is_err());
    let mut future = bytes;
    future[4] = 2;
    assert!(PlayerRecord::decode(&future).is_err());
}

#[test]
fn legacy_import_reads_without_touching_the_files() {
    let dir = temp("legacy");
    assert_eq!(import_legacy(&dir).unwrap(), PlayerRecordLoad::default());
    std::fs::write(dir.join("player.json"), "P").unwrap();
    std::fs::write(dir.join("vitals.txt"), "respawn 1 2 3\n11 99").unwrap();
    let got = import_legacy(&dir).unwrap();
    assert_eq!(got.source, RecordSource::Legacy(dir.clone()));
    assert_eq!(got.record.player.as_deref(), Some("P"));
    assert_eq!(got.record.vitals.as_deref(), Some("respawn 1 2 3\n11 99"));
    assert_eq!(got.record.diet, None);
    assert_eq!(
        std::fs::read_to_string(dir.join("vitals.txt")).unwrap(),
        "respawn 1 2 3\n11 99"
    );
    std::fs::write(dir.join("diet.txt"), [0xff, 0xfe]).unwrap();
    assert!(import_legacy(&dir).is_err(), "不可读的侧车拒开");
    std::fs::remove_dir_all(dir).unwrap();
}
