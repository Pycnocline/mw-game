//! 编码往返、提交确定性与经世界接线。

mod common;
use common::*;
use mw_items::ItemStack;
use mw_mod_player::*;
use mw_runtime::action::Stage as _;
use mw_runtime::{Domain, ModuleSet, RawCmd, ResKey, System, WorldConfig};

fn key(k: &str) -> ResKey {
    ResKey::plain(k)
}

fn busy_state() -> PlayersState {
    let mut st = state_with(&[1, 2]);
    let r = st.registry_arc();
    let tagged = r.with_entry(stack(&r, "stone", 5), "tag", Some(vec![1, 2]));
    run(
        &mut st,
        &intent(
            1,
            Op::Give {
                key: key("log"),
                count: 70,
            },
        ),
    )
    .unwrap();
    run(
        &mut st,
        &intent(
            1,
            Op::Give {
                key: key("pick"),
                count: 1,
            },
        ),
    )
    .unwrap();
    run(&mut st, &intent(1, inv(InvKind::Select, 2, 0, 0))).unwrap();
    run(&mut st, &intent(1, Op::WearHeld { amount: 2 })).unwrap();
    run(&mut st, &intent(1, inv(InvKind::Click, 0, 0, 1))).unwrap();
    run(
        &mut st,
        &intent(
            1,
            Op::BindRespawn {
                pos: [1.0, 2.0, 3.0],
                bed: None,
            },
        ),
    )
    .unwrap();
    run(&mut st, &intent(2, Op::SwitchMode(Mode::Creative))).unwrap();
    let core = st.remove(2).unwrap();
    let mut core = core;
    core.creative.inv.set(3, Some::<ItemStack>(tagged));
    st.insert(2, core, 5);
    st
}

#[test]
fn state_codec_roundtrips_and_rejects_damage() {
    let st = busy_state();
    let sys = PlayerSystem::with_state(st.clone());
    let bytes = sys.save();
    let back = sys.restore(1, &bytes).unwrap();
    assert_eq!(back.save(), bytes);
    assert_eq!(back.state().core(1), st.core(1));
    assert_eq!(back.state().core(2), st.core(2));
    assert_eq!(
        (back.state().rev(1), back.state().updated_ms(2)),
        (st.rev(1), Some(5))
    );
    assert!(sys.restore(2, &bytes).is_err());
    assert!(sys.restore(1, &bytes[..bytes.len() - 1]).is_err());
    let mut extra = bytes.clone();
    extra.push(0);
    assert!(sys.restore(1, &extra).is_err());
}

#[test]
fn stage_codec_roundtrips_and_applies_identically() {
    let mut st = state_with(&[1]);
    let stage = {
        let view: &dyn PlayerRead = &st;
        let mut stage = PlayerStage::default();
        for op in [
            Op::Give {
                key: key("log"),
                count: 5,
            },
            inv(InvKind::Click, 0, 0, 0),
            inv(InvKind::Lock, 11, 0, 0),
            inv(InvKind::Lock, 4, 0, 0),
            Op::SwitchMode(Mode::Creative),
            Op::BindRespawn {
                pos: [0.0; 3],
                bed: Some([1, 2, 3]),
            },
        ] {
            let c = PlayerDomain::check(view, &intent(1, op)).unwrap();
            PlayerDomain::apply(view, &mut stage, &c.plan).unwrap();
        }
        stage
    };
    let bytes = stage.encode();
    let decoded = PlayerStage::decode(&bytes).unwrap();
    assert_eq!(decoded, stage);
    assert_eq!(decoded.encode(), bytes);
    assert!(PlayerStage::decode(&bytes[..bytes.len() - 2]).is_err());
    commit(&mut st, decoded, 7);
    assert_eq!(
        st.core(1).unwrap().survival.locked,
        vec![4, 11],
        "锁定格表随差量写入并升序"
    );
    // 同一暂存里后一个 apply 看得到前一个的结果：点选拿起了刚放入的 5 件原木。
    assert_eq!(
        st.core(1).unwrap().survival.cursor.0.map(|s| s.count),
        Some(5)
    );
    assert_eq!(st.core(1).unwrap().mode, Mode::Creative);
    assert!(PlayerStage::default().is_empty());
}

#[test]
fn commit_is_deterministic_and_empty_stage_keeps_revision() {
    let (a, b) = (busy_state(), busy_state());
    assert_eq!(
        PlayerSystem::with_state(a.clone()).save(),
        PlayerSystem::with_state(b).save()
    );
    let mut a = a;
    let rev = a.rev(1);
    commit(&mut a, PlayerStage::default(), 99);
    assert_eq!(a.rev(1), rev);
    let ghost = PlayerStage::decode(&PlayerStage::default().encode()).unwrap();
    commit(&mut a, ghost, 99);
    assert_eq!(a.updated_ms(1), Some(1_000));
}

#[test]
fn module_registers_and_commits_through_world() {
    let mut set = ModuleSet::new();
    set.add(PlayerModule::new(reg()));
    let mut w = set
        .build(WorldConfig {
            seed: 1,
            tick_ms: 50,
            threads: 1,
        })
        .unwrap();
    assert_eq!(
        w.snapshot_of::<PlayersSnapshot>(PLAYER_ID).unwrap().1.revs,
        vec![]
    );
    let cmd = |op, payload| RawCmd {
        target: PLAYER_ID.into(),
        player: 1,
        op,
        expected_revision: 0,
        payload,
    };
    let mut ghost = PlayerStage::default();
    {
        let st = state_with(&[3]);
        let view: &dyn PlayerRead = &st;
        let c = PlayerDomain::check(view, &intent(3, Op::SwitchMode(Mode::Creative))).unwrap();
        PlayerDomain::apply(view, &mut ghost, &c.plan).unwrap();
    }
    assert!(w.submit(cmd(1, ghost.encode())).is_err());
    assert!(w.submit(cmd(2, b"junk".to_vec())).is_err());
    assert!(w.submit(cmd(3, PlayerStage::default().encode())).is_ok());
    assert_eq!(MANIFEST.domains, &[PLAYER_ID]);
}

#[test]
fn progress_ops_stage_roundtrip_and_state_codec_tail() {
    let mut st = state_with(&[1, 2]);
    // 默认进度不写入额外尾段，往返后仍全零。
    let base_bytes = PlayerSystem::with_state(st.clone()).save();
    run(&mut st, &intent(1, Op::AwardXp { amount: 60 })).unwrap();
    run(&mut st, &intent(1, Op::SpendXp { amount: 25 })).unwrap();
    assert!(run(&mut st, &intent(1, Op::SpendXp { amount: 100 })).is_err());
    run(&mut st, &intent(1, Op::BumpEnchNonce)).unwrap();

    let stage = {
        let view: &dyn PlayerRead = &st;
        let mut s = PlayerStage::default();
        for op in [Op::AwardXp { amount: 10 }, Op::BumpEnchNonce] {
            let c = PlayerDomain::check(view, &intent(1, op)).unwrap();
            PlayerDomain::apply(view, &mut s, &c.plan).unwrap();
        }
        s
    };
    let decoded_stage = PlayerStage::decode(&stage.encode()).unwrap();
    assert_eq!(decoded_stage, stage);
    commit(&mut st, decoded_stage, 10);
    let p = st.core(1).unwrap().progress;
    assert_eq!((p.xp, p.total_xp_earned, p.ench_nonce), (45, 70, 2));

    let sys = PlayerSystem::with_state(st.clone());
    let with_tail = sys.save();
    assert!(with_tail.len() > base_bytes.len());
    let back = sys.restore(1, &with_tail).unwrap();
    assert_eq!(back.state().core(1).unwrap().progress, p);
    assert_eq!(
        back.state().core(2).unwrap().progress,
        mw_items::PlayerProgress::default()
    );
    // 旧档（无 MWPG 尾段）读取为全零。
    let legacy = sys.restore(1, &base_bytes).unwrap();
    assert_eq!(
        legacy.state().core(1).unwrap().progress,
        mw_items::PlayerProgress::default()
    );
}
