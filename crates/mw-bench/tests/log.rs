use mw_bench::*;
use std::collections::BTreeMap;
const TEXT: &str = concat!(
    "{\"format\":\"mw-game/command-log/v1\",\"seed\":0,\"target\":\"order-line\"}\n",
    "{\"at_ms\":25,\"kind\":\"press_off\",\"seq\":1}\n",
    "{\"at_ms\":40,\"kind\":\"press_on\",\"seq\":2}\n"
);
#[test]
fn log_round_trip() {
    let mut log = CommandLog::parse(TEXT).unwrap();
    assert_eq!(log.to_text(), TEXT);
    assert_eq!(
        log,
        CommandLog::from_fixture_commands(&[(25, 1, "press_off"), (40, 2, "press_on")]).unwrap()
    );
    let cmds = log.to_power_commands().unwrap();
    assert_eq!(
        (cmds[0].at_ms, cmds[0].seq, cmds[0].powered),
        (25, 1, false)
    );
    assert_eq!((cmds[1].at_ms, cmds[1].seq, cmds[1].powered), (40, 2, true));
    log.entries[0].args.insert("amount".into(), -1);
    assert_eq!(CommandLog::parse(&log.to_text()), Ok(log.clone()));
    assert!(log.to_power_commands().is_err());
}
#[test]
fn malformed_logs() {
    use LogError::*;
    assert_eq!(
        CommandLog::parse(&TEXT.replace("40", "20")),
        Err(OutOfOrder(3))
    );
    assert_eq!(
        CommandLog::parse(&TEXT.replace("40", "25").replace("seq\":2", "seq\":1")),
        Err(DuplicateKey(3))
    );
    assert_eq!(
        CommandLog::parse(&TEXT.replace("/v1", "/v0")),
        Err(BadHeader)
    );
    assert_eq!(
        CommandLog::parse(&TEXT.replace("25,", "25,\"x\":0,")),
        Err(UnknownField(2))
    );
    assert_eq!(
        CommandLog::parse(&TEXT.replace("25,", "25.5,")),
        Err(BadLine(2))
    );
    assert_eq!(
        CommandLog::parse(&TEXT.replace("40,", "40,\"args\":{\"a\":null},")),
        Err(BadLine(3))
    );
}
#[test]
fn digest_vectors() {
    assert_eq!(Digester::new().finish(), 0xcbf29ce484222325);
    let mut obs = Observation {
        at_ms: 0,
        fields: BTreeMap::new(),
    };
    assert_eq!(obs.digest(), 0xa8c7f832281a39c5);
    obs.at_ms = 10000;
    obs.fields.insert("pressed".into(), 100);
    obs.fields.insert("in_transit".into(), 100);
    obs.fields.insert("delivered".into(), 0);
    assert_eq!(obs.digest(), 0xa7b36d6df4fe5ed1);
    let other = Observation {
        at_ms: 10000,
        fields: BTreeMap::from([
            ("delivered".into(), 0),
            ("in_transit".into(), 100),
            ("pressed".into(), 100),
        ]),
    };
    assert_eq!(obs.digest(), other.digest());
    for i in 1..=1000 {
        obs.fields.insert("pressed".into(), -i);
        let mut changed = obs.clone();
        changed.fields.insert("pressed".into(), i);
        assert_ne!(obs.digest(), changed.digest());
        changed.fields.remove("pressed");
        changed.fields.insert(format!("x{i}"), -i);
        assert_ne!(obs.digest(), changed.digest());
    }
}
