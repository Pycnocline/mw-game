//! SURVEY 实际命令记录的幂等、读档、线程与停用验证。
use mw_mod_survey::{SurveyModule, SurveySnapshot, SURVEY_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build(threads: usize, enabled: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(SurveyModule::with_world(Source));
    if !enabled {
        set.disable(SURVEY_ID);
    }
    set.build(WorldConfig {
        threads,
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(SURVEY_ID).unwrap();
    let cmd = RawCmd {
        target: SURVEY_ID.into(),
        player,
        op: expected_revision + 1,
        expected_revision,
        payload: text.as_bytes().to_vec(),
    };
    let before = w.digest();
    let Ok(receipt) = w.submit(cmd.clone()) else {
        assert_eq!(before, w.digest());
        return Err(text.into());
    };
    let after = w.digest();
    assert_eq!(w.submit(cmd).unwrap(), receipt);
    assert_eq!(after, w.digest());
    Ok(receipt.output)
}

fn snap(w: &World) -> &SurveySnapshot {
    w.snapshot::<SurveySnapshot>().unwrap().1
}

fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = build(1, false);
    assert_eq!(off.load(&mut store).unwrap().kept_domains, vec![SURVEY_ID]);
    assert!(off.snapshot::<SurveySnapshot>().is_none());
    off.save(&mut store).unwrap();
    off.step().unwrap();
    let mut next = build(threads, true);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}
use mw_survey::{DepositInfo, FieldInfo, SiteKey, SiteKind, SurveyWorld};

const DEPOSIT: SiteKey = SiteKey {
    kind: SiteKind::Deposit,
    pos: [96, 12, 0],
};
const FIELD: SiteKey = SiteKey {
    kind: SiteKind::FluidField,
    pos: [9, 0, 0],
};
struct Source;
impl SurveyWorld for Source {
    fn deposits_in(&self, _: i64, _: i64, _: i64, _: i64) -> Vec<DepositInfo> {
        vec![DepositInfo {
            key: DEPOSIT,
            main: "copper".into(),
            comps: vec![],
            band: 1,
            remaining: 9,
            root: DEPOSIT.pos,
        }]
    }
    fn fields_in(&self, _: i64, _: i64, _: i64, _: i64) -> Vec<FieldInfo> {
        vec![FieldInfo {
            key: FIELD,
            fluid: "water".into(),
            reserve_permille: 550,
        }]
    }
    fn field_position(&self, _: &FieldInfo) -> [i64; 3] {
        [147, 0, 0]
    }
}

#[test]
fn measurements_belong_to_the_layer_not_the_personal_map() {
    let play = |threads: usize, steps: &[u64]| {
        let mut w = build(threads, true);
        assert!(run(&mut w, 10, "waypoint home 1 2 3").is_err());
        assert!(run(&mut w, 10, "scan 4 0 0 0").is_err());
        run(&mut w, 10, "scan 2 0 0 0").unwrap();
        assert_eq!(snap(&w).extractors(10), [DEPOSIT]);
        assert!(snap(&w).project(10, DEPOSIT).unwrap().reading.is_none());
        assert!(snap(&w).project(10, FIELD).is_none());
        run(&mut w, 10, "reveal 0 0 1").unwrap();
        run(&mut w, 10, "scan 3 0 0 0").unwrap();
        let mut w = reload(&w, threads);
        for dt in steps {
            w.advance(*dt).unwrap();
        }
        run(&mut w, 10, "mined 96 12 0").unwrap();
        assert!(snap(&w).project(8, DEPOSIT).is_none());
        run(&mut w, 10, "share 8").unwrap();
        assert_eq!(
            snap(&w)
                .project(8, DEPOSIT)
                .unwrap()
                .reading
                .unwrap()
                .remaining,
            8
        );
        assert_eq!(
            snap(&w)
                .project(8, FIELD)
                .unwrap()
                .reading
                .unwrap()
                .remaining,
            550
        );
        assert!(snap(&w).seen(10, [1, -1]));
        assert!(!snap(&w).seen(8, [1, -1]));
        assert_eq!(snap(&w).scroll(8, 100), snap(&w).scroll(10, 100));
        w.digest()
    };
    let expected = play(1, &[100]);
    for n in [2, 4, 8] {
        assert_eq!(expected, play(n, &[3, 18, 79]));
    }
}

#[test]
fn probe_reset_and_drill_trophy_survive_reload() {
    let mut w = build(1, true);
    assert_eq!(
        run(&mut w, 1, "probe solid solid ore water").unwrap(),
        vec![3, 3]
    );
    assert_eq!(
        run(&mut w, 1, "probe solid solid solid ore").unwrap(),
        Vec::<u8>::new()
    );
    assert!(run(&mut w, 1, "probe moss").is_err());
    run(&mut w, 1, "discover deposit 1 2 3").unwrap();
    assert!(run(&mut w, 1, "reset 0").is_err());
    assert_eq!(snap(&w).count(1, SiteKind::Deposit), 1);
    run(&mut w, 1, "reset 1").unwrap();
    assert_eq!(snap(&w).count(1, SiteKind::Deposit), 0);
    assert_eq!(run(&mut w, 1, "drill 1").unwrap(), vec![0]);
    w.advance(599_999).unwrap();
    let mut w = reload(&w, 2);
    assert_eq!(run(&mut w, 1, "drill 1").unwrap(), vec![0]);
    w.advance(1).unwrap();
    assert_eq!(run(&mut w, 1, "drill 1").unwrap(), vec![1]);
    let mut w = reload(&w, 4);
    assert_eq!(run(&mut w, 1, "drill 0").unwrap(), vec![1]);
}
