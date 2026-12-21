//! GATES 实际命令记录的幂等、读档、线程与停用验证。
use mw_mod_gates::{GatesModule, GatesSnapshot, GATES_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build(threads: usize, enabled: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(GatesModule);
    if !enabled {
        set.disable(GATES_ID);
    }
    set.build(WorldConfig {
        threads,
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(GATES_ID).unwrap();
    let cmd = RawCmd {
        target: GATES_ID.into(),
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

fn snap(w: &World) -> &GatesSnapshot {
    w.snapshot::<GatesSnapshot>().unwrap().1
}

fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = build(1, false);
    assert_eq!(off.load(&mut store).unwrap().kept_domains, vec![GATES_ID]);
    assert!(off.snapshot::<GatesSnapshot>().is_none());
    off.save(&mut store).unwrap();
    off.step().unwrap();
    let mut next = build(threads, true);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}
use mw_gates::LinkPhase;

#[test]
fn dial_access_return_and_recovery_are_deterministic() {
    let play = |threads, steps: &[u64]| {
        let mut w = build(threads, true);
        let address = run(&mut w, 1, "gate 3 deep").unwrap();
        run(&mut w, 1, "supply 9000 40 50").unwrap();
        w.advance(7).unwrap();
        run(&mut w, 1, "dial 0 3").unwrap();
        assert!(run(&mut w, 1, "dial 0 3").is_err());
        assert!(run(&mut w, 2, "pass 4").is_err());
        w.advance(5000).unwrap();
        assert_eq!(snap(&w).link.unwrap().1, LinkPhase::Open);
        assert_eq!(snap(&w).ends.in_transit, 20);
        assert!(run(&mut w, 2, "pass 2").is_err());
        assert_eq!(run(&mut w, 2, "pass 3").unwrap(), address);
        let mut w = reload(&w, threads);
        for dt in steps {
            w.advance(*dt).unwrap();
        }
        assert_eq!(snap(&w).ends.receiver_stock, 20);
        assert_eq!(snap(&w).ends.in_transit, 20);
        run(&mut w, 1, "close").unwrap();
        assert_eq!(snap(&w).ends.sender_stock, 20);
        assert_eq!(snap(&w).ends.in_transit, 0);
        reload(&w, threads).digest()
    };
    let expected = play(1, &[1000]);
    for t in [2, 4, 8] {
        assert_eq!(expected, play(t, &[300, 699, 1]));
    }
}

#[test]
fn trial_expires_at_left_edge_and_unlocks_only_once() {
    let mut w = build(1, true);
    assert!(run(&mut w, 1, "trial 2 40").is_err());
    run(&mut w, 1, "trial 1 20").unwrap();
    w.advance(299999).unwrap();
    assert_eq!(snap(&w).trials[&1].0.in_window, 20);
    let mut w = reload(&w, 2);
    w.advance(1).unwrap();
    assert_eq!(snap(&w).trials[&1].0.in_window, 0);
    run(&mut w, 1, "trial 1 40").unwrap();
    assert!(!snap(&w).trials[&1].0.unlocked);
    run(&mut w, 1, "trial 1 20").unwrap();
    run(&mut w, 1, "trial 2 40").unwrap();
    run(&mut w, 1, "trial 1 120").unwrap();
    let mut w = reload(&w, 2);
    w.advance(300000).unwrap();
    assert_eq!(snap(&w).trials[&1].1, 1);
    assert!(snap(&w).trials[&2].0.unlocked);
}

#[test]
fn entrance_and_record_survive_reload() {
    let mut w = build(1, true);
    assert_eq!(run(&mut w, 1, "entrance").unwrap(), vec![1]);
    assert_eq!(run(&mut w, 1, "entrance").unwrap(), vec![0]);
    run(&mut w, 1, "trial 1 30").unwrap();
    w.advance(300000).unwrap();
    run(&mut w, 1, "trial 1 10").unwrap();
    assert_eq!(snap(&w).records[&1], 30);
    let w = reload(&w, 4);
    assert!(snap(&w).entrance_open);
    assert_eq!(snap(&w).records[&1], 30);
}
