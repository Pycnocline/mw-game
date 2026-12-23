//! 编码往返、提交确定性、旧档导入与经世界接线。

mod common;
use common::*;
use mw_mod_vitals::*;
use mw_runtime::action::Stage as _;
use mw_runtime::{Domain, ModuleSet, RawCmd, System, WorldConfig};

fn busy() -> VitalsState {
    let mut st = state_with(&[1, 2]);
    run(&mut st, &intent(1, dmg(7, DamageSource::Lava))).unwrap();
    run(&mut st, &intent(1, Op::SetCreative(true))).unwrap();
    let env = Surroundings {
        head_in_water: true,
        ..Surroundings::default()
    };
    run(&mut st, &intent(2, tick(1_234, env))).unwrap();
    run(&mut st, &intent(2, dmg(99, DamageSource::Command))).unwrap();
    st
}

#[test]
fn save_restore_roundtrip_and_rejects_corruption() {
    let sys = VitalsSystem::with_state(busy());
    let bytes = sys.save();
    let back = sys.restore(1, &bytes).unwrap();
    assert_eq!(back.save(), bytes);
    for id in [1, 2] {
        assert_eq!(back.state().rec(id), sys.state().rec(id));
        assert_eq!(back.state().rev(id), sys.state().rev(id));
    }
    assert_eq!(back.state().rec(2).unwrap().death_seq, 1);
    assert!(sys.restore(2, &bytes).is_err());
    assert!(sys.restore(1, &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(sys.restore(1, &extra).is_err());
    // 死亡标志与生命不符：把玩家 2（已死亡）的标志位清零。
    let mut bad = bytes.clone();
    let flags_at = bytes.len() - 9;
    assert_eq!(bad[flags_at] & 1, 1);
    bad[flags_at] = 0;
    assert!(sys.restore(1, &bad).is_err());
    let mut dup = VitalsStage::default().encode();
    dup[0] = 2;
    assert!(VitalsStage::decode(&dup).is_err());
}

#[test]
fn stage_roundtrip_and_deterministic_commit() {
    let (mut a, mut b) = (busy(), busy());
    let stage = {
        let view: &dyn VitalsRead = &a;
        let mut stage = VitalsStage::default();
        for op in [
            tick(777, Surroundings::default()),
            dmg(3, DamageSource::Fire),
        ] {
            let c = VitalsDomain::check(view, &intent(1, op)).unwrap();
            VitalsDomain::apply(view, &mut stage, &c.plan).unwrap();
        }
        stage
    };
    let bytes = stage.encode();
    let decoded = VitalsStage::decode(&bytes).unwrap();
    assert_eq!(decoded, stage);
    assert_eq!(decoded.encode(), bytes);
    assert!(VitalsStage::decode(&bytes[..bytes.len() - 2]).is_err());
    commit(&mut a, stage, 5);
    commit(&mut b, decoded, 5);
    assert_eq!(
        VitalsSystem::with_state(a.clone()).save(),
        VitalsSystem::with_state(b).save()
    );
    let rev = a.rev(1);
    commit(&mut a, VitalsStage::default(), 99);
    assert_eq!((a.rev(1), a.updated_ms(1)), (rev, Some(5)));
    assert!(VitalsStage::default().is_empty());
}

#[test]
fn legacy_text_import() {
    let cfg = VitalsConfig::default();
    let l = parse_legacy(&cfg, "respawn 1.5 64 -3\n11 9000");
    assert_eq!(l.respawn, Some([1.5, 64.0, -3.0]));
    assert_eq!(
        (l.rec.health(), l.rec.air_ms(), l.rec.death_seq),
        (11, 9000, 0)
    );
    let l = parse_legacy(&cfg, "7 15000");
    assert_eq!((l.respawn, l.rec.health()), (None, 7));
    // 死在存档里、读不懂、坏的重生点：都给满生命，不读档即死。
    for text in ["0 100", "", "junk", "respawn 1 2\n"] {
        let l = parse_legacy(&cfg, text);
        assert_eq!(
            (l.rec.health(), l.rec.is_dead(), l.respawn),
            (20, false, None)
        );
    }
}

#[test]
fn starve_timer_round_trips_and_zero_stays_v1_compatible() {
    let mut st = state_with(&[1]);
    let starve = Surroundings {
        starving: true,
        ..Surroundings::default()
    };
    run(&mut st, &intent(1, tick(1_250, starve))).unwrap();
    assert_eq!(st.rec(1).unwrap().snap.starve_ms, 1_250);
    let sys = VitalsSystem::with_state(st.clone());
    let bytes = sys.save();
    let back = sys.restore(1, &bytes).unwrap();
    assert_eq!(back.state().rec(1).unwrap().snap.starve_ms, 1_250);
    assert_eq!(back.save(), bytes);
}

#[test]
fn legacy_vitals_to_text_round_trips() {
    let cfg = VitalsConfig::default();
    let mut v = mw_vitals::Vitals::default();
    v.apply_damage(DamageSource::Other, 5);
    assert_eq!(parse_legacy(&cfg, &v.to_text()).rec.health(), 15);
}

#[test]
fn module_registers_and_commits_through_world() {
    let mut set = ModuleSet::new();
    set.add(VitalsModule::default());
    let mut w = set
        .build(WorldConfig {
            seed: 1,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    assert_eq!(
        w.snapshot_of::<VitalsSnapshot>(VITALS_ID).unwrap().1.revs,
        vec![]
    );
    let cmd = |op, payload| RawCmd {
        target: VITALS_ID.into(),
        player: 1,
        op,
        expected_revision: 0,
        payload,
    };
    let mut ghost = VitalsStage::default();
    {
        let st = state_with(&[3]);
        let view: &dyn VitalsRead = &st;
        let c = VitalsDomain::check(view, &intent(3, Op::SetCreative(true))).unwrap();
        VitalsDomain::apply(view, &mut ghost, &c.plan).unwrap();
    }
    assert!(w.submit(cmd(1, ghost.encode())).is_err());
    assert!(w.submit(cmd(2, b"junk".to_vec())).is_err());
    assert!(w.submit(cmd(3, VitalsStage::default().encode())).is_ok());
    assert_eq!(MANIFEST.domains, &[VITALS_ID]);
}
