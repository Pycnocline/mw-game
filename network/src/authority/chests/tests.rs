//! 权威容器的读档与批次提交。
use super::*;
use mw_runtime::MemoryStore;

fn items() -> Arc<ItemRegistry> {
    Arc::new(mw_sandbox::builtin().unwrap().0)
}

/// 在 `[1, 2, 3]` 创建一个空箱子的差量。
fn created(host: &ChestHost) -> ContainersStage {
    let snap = host.snap(&[[1, 2, 3]]);
    let intent = Intent::Create {
        pos: [1, 2, 3],
        kind: Kind::Chest,
        slots: CHEST_SLOTS as u32,
    };
    let checked = ContainersDomain::check(&snap, &intent).unwrap();
    let mut stage = ContainersStage::default();
    ContainersDomain::apply(&snap, &mut stage, &checked.plan).unwrap();
    stage
}

#[test]
fn a_missing_domain_is_empty_and_a_clean_host_writes_nothing() {
    let mut store = MemoryStore::default();
    let mut host = ChestHost::load(&mut store, items(), &WorldMeta::default()).unwrap();
    assert_eq!(host.rev(), 0);
    assert!(host.stage_save(&mut store).unwrap().is_none());
    assert!(store.read_state(CHESTS_STATE).unwrap().is_none());
}

#[test]
fn commits_bump_the_revision_and_save_only_when_dirty_then_round_trip() {
    let reg = items();
    let mut store = MemoryStore::default();
    let mut host = ChestHost::load(&mut store, reg.clone(), &WorldMeta::default()).unwrap();
    let stage = created(&host);
    let part = host.part(&stage).unwrap();
    assert_eq!((part.pre, part.post), (0, 1));
    host.commit(stage, 0);
    assert_eq!((host.rev(), host.pos_rev([1, 2, 3])), (1, 1));
    assert!(host.part(&ContainersStage::default()).is_none());
    host.commit(ContainersStage::default(), 0);
    assert_eq!(host.rev(), 1, "空差量不改修订");
    let rev = host.stage_save(&mut store).unwrap();
    assert_eq!(rev, Some(1));
    host.mark_saved(1);
    assert!(
        host.stage_save(&mut store).unwrap().is_none(),
        "清脏后不再写"
    );
    let back = ChestHost::load(&mut store, reg, &WorldMeta::default()).unwrap();
    assert_eq!(back.rev(), 1);
    assert_eq!(
        back.snap(&[[1, 2, 3]])
            .chest([1, 2, 3])
            .unwrap()
            .slots()
            .len(),
        CHEST_SLOTS
    );
}

#[test]
fn corrupt_or_malformed_domains_are_refused_not_treated_as_empty() {
    let mut store = MemoryStore::default();
    store.write_state(CHESTS_STATE, b"\x03junk").unwrap();
    let err = ChestHost::load(&mut store, items(), &WorldMeta::default())
        .err()
        .unwrap();
    assert!(err.to_string().contains("chests"), "{err}");
    let mut store = MemoryStore::default();
    store.write_state(CHESTS_REV_STATE, &[1, 2, 3]).unwrap();
    assert!(ChestHost::load(&mut store, items(), &WorldMeta::default()).is_err());
}
#[test]
fn disposal_journal_replays_and_save_restores_only_a_small_window_summary() {
    use mw_mod_containers::disposal::{Disposal, DisposalSummary};
    use mw_runtime::action::ResKey;
    let mut store = MemoryStore::default();
    let mut a = ChestHost::load(&mut store, items(), &WorldMeta::default()).unwrap();
    let mut b = ChestHost::load(&mut store, items(), &WorldMeta::default()).unwrap();
    let mut d = Disposal::default();
    let pos = [1, 2, 3];
    for at in [100, 200] {
        d.append(
            at,
            ResKey::new("dirt", vec![("hidden".into(), vec![17; 128])]),
            5,
        )
        .unwrap();
        let mut stage = ContainersStage::default();
        stage.set_disposal(pos, d.clone());
        let part = a.part(&stage).unwrap();
        a.commit(stage, at);
        assert_eq!(b.rev(), part.pre);
        b.commit(ContainersStage::decode(&part.stage).unwrap(), at);
        assert_eq!(b.rev(), part.post);
        assert_eq!(a.containers.disposals, b.containers.disposals);
    }
    b.stage_save(&mut store).unwrap();
    let restored = ChestHost::load(&mut store, items(), &WorldMeta::default()).unwrap();
    assert_eq!(restored.containers.disposals, a.containers.disposals);
    for (t, n) in [(60_099, 2), (60_100, 1), (60_200, 0)] {
        let data = restored.query(pos, t).unwrap().data.unwrap();
        assert_eq!(data.len(), 5);
        assert_eq!(DisposalSummary::decode(&data).unwrap().stacks, n);
    }
}

#[test]
fn sink_journal_keeps_the_net_loss_after_expiry_and_refill() {
    use mw_mod_containers::disposal::{Disposal, DisposalSummary};
    use mw_runtime::action::ResKey;
    let mut store = MemoryStore::default();
    let mut host = ChestHost::load(&mut store, items(), &WorldMeta::default()).unwrap();
    let pos = [7, 65, 0];
    let mut d = Disposal::default();
    d.pour(0, ResKey::plain("bucket_water")).unwrap();
    d.pour(500, ResKey::plain("bucket_lava")).unwrap();
    for at in [500, 60_000] {
        if at == 60_000 {
            assert_eq!(d.refill(at).unwrap().len(), 1)
        }
        let mut stage = ContainersStage::default();
        stage.set_disposal(pos, d.clone());
        let part = host.part(&stage).unwrap();
        host.commit(ContainersStage::decode(&part.stage).unwrap(), at);
    }
    host.stage_save(&mut store).unwrap();
    let back = ChestHost::load(&mut store, items(), &WorldMeta::default()).unwrap();
    let bytes = back.query(pos, 65_000).unwrap().data.unwrap();
    let summary = DisposalSummary::decode(&bytes).unwrap();
    assert_eq!(summary.lost, [1000, 0]);
    assert_eq!(summary.stacks, 0);
}
