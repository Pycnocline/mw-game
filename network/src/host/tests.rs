use mw_network::save_read::validate_save_metadata;
use mw_save::WorldMeta;
use std::fs;

#[test]
fn validates_generator_pin_and_rejects_pending_journal() {
    let dir = tempfile::tempdir().unwrap();
    assert!(validate_save_metadata(dir.path(), &WorldMeta::default()).is_ok());

    for valid in ["1", "2"] {
        let meta = WorldMeta {
            records: [("generator.version".into(), valid.into())].into(),
            ..WorldMeta::default()
        };
        assert!(validate_save_metadata(dir.path(), &meta).is_ok());
    }
    for invalid in ["0", "3", "abc", ""] {
        let meta = WorldMeta {
            records: [("generator.version".into(), invalid.into())].into(),
            ..WorldMeta::default()
        };
        assert!(validate_save_metadata(dir.path(), &meta).is_err());
    }
    let blank_preset = WorldMeta {
        records: [("generator.preset".into(), "   ".into())].into(),
        ..WorldMeta::default()
    };
    assert!(validate_save_metadata(dir.path(), &blank_preset).is_err());

    fs::write(dir.path().join("migrate.journal"), b"pending").unwrap();
    assert!(validate_save_metadata(dir.path(), &WorldMeta::default()).is_err());
}
