use mw_bench::*;
use std::collections::BTreeMap;
struct Toy {
    at: u64,
    on: bool,
    active: u64,
}
impl Replayable for Toy {
    fn advance_to(&mut self, at: u64) -> Result<(), String> {
        let dt = at.checked_sub(self.at).ok_or("backwards")?;
        if self.on {
            self.active += dt;
        }
        self.at = at;
        Ok(())
    }
    fn apply(&mut self, e: &LogEntry) -> Result<(), String> {
        assert_eq!(self.at, e.at_ms);
        self.on = e.kind == "press_on";
        Ok(())
    }
    fn observe(&self) -> Observation {
        Observation {
            at_ms: self.at,
            fields: BTreeMap::from([
                ("units".into(), (self.active / 10) as i64),
                ("progress".into(), (self.active % 10) as i64),
                ("powered".into(), i64::from(self.on)),
            ]),
        }
    }
    fn save(&self) -> Vec<u8> {
        let mut b = self.at.to_le_bytes().to_vec();
        b.extend(self.active.to_le_bytes());
        b.push(u8::from(self.on));
        b
    }
    fn load(&mut self, b: &[u8]) -> Result<(), String> {
        self.at = u64::from_le_bytes(b[..8].try_into().unwrap());
        self.active = u64::from_le_bytes(b[8..16].try_into().unwrap());
        self.on = b[16] != 0;
        Ok(())
    }
}
fn run(log: &CommandLog, at: &[u64], step: Stepping, save_load_at: Option<u64>) -> Vec<Checkpoint> {
    replay(
        &mut Toy {
            at: 0,
            on: true,
            active: 0,
        },
        log,
        at,
        &ReplayOpts { step, save_load_at },
    )
    .unwrap()
}
fn demo(t: u64, step: Stepping, save: Option<u64>) -> Vec<Checkpoint> {
    let log =
        CommandLog::from_fixture_commands(&[(t, 1, "press_off"), (40, 2, "press_on")]).unwrap();
    run(&log, &[10, 25, 40, 100], step, save)
}
#[test]
fn three_schedules() {
    let expected = demo(25, Stepping::Direct, None);
    for (c, (n, p, on)) in expected
        .iter()
        .zip([(1, 0, 1), (2, 5, 0), (2, 5, 1), (8, 5, 1)])
    {
        assert_eq!(
            (c.fields["units"], c.fields["progress"], c.fields["powered"]),
            (n, p, on)
        )
    }
    assert_eq!(expected, demo(25, Stepping::Every(7), None));
    assert!(compare(&expected, &demo(25, Stepping::Direct, Some(30))).is_empty());
}
#[test]
fn first_changed_field() {
    let a = demo(25, Stepping::Direct, None);
    let b = demo(26, Stepping::Direct, None);
    let diff = compare(&a, &b);
    assert_eq!(diff[0].at_ms, 25);
    assert_eq!(diff[0].fields, [("powered".into(), Some(0), Some(1))]);
    assert_eq!(diff[1].at_ms, 40);
    assert_eq!(diff[1].fields, [("progress".into(), Some(5), Some(6))]);
    let missing = compare(&a[1..], &a);
    assert_eq!(missing.len(), 1);
    assert_eq!(missing[0].at_ms, 10);
    assert!(missing[0]
        .fields
        .iter()
        .all(|(_, l, r)| l.is_none() && r.is_some()))
}
#[test]
fn seeded_replay_and_resume() {
    let mut seed = 79u64;
    let mut draw = || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for _ in 0..250 {
        let mut t = 0;
        let entries: Vec<_> = (1..=50)
            .map(|i| {
                t += draw() % 10;
                (
                    t,
                    i,
                    if draw() % 2 == 0 {
                        "press_on"
                    } else {
                        "press_off"
                    },
                )
            })
            .collect();
        let log = CommandLog::from_fixture_commands(&entries).unwrap();
        let probes: Vec<_> = (0..=500).step_by(11).collect();
        let a = run(&log, &probes, Stepping::Direct, None);
        let b = run(&log, &probes, Stepping::Every(1 + draw() % 50), None);
        let c = run(&log, &probes, Stepping::Direct, Some(draw() % 500));
        assert_eq!(a, b);
        assert_eq!(a, c);
    }
}
