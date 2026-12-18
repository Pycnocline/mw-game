//! MAGIC 实际命令记录的幂等、读档、线程与停用验证。
use mw_mod_magic::{MagicModule, MagicSnapshot, MAGIC_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn build(threads: usize, enabled: bool) -> World {
    let mut set = ModuleSet::new();
    set.add(MagicModule);
    if !enabled {
        set.disable(MAGIC_ID);
    }
    set.build(WorldConfig {
        threads,
        seed: 17,
        ..Default::default()
    })
    .unwrap()
}

fn run(w: &mut World, player: u64, text: &str) -> Result<Vec<u8>, String> {
    let expected_revision = w.revision(MAGIC_ID).unwrap();
    let cmd = RawCmd {
        target: MAGIC_ID.into(),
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

fn snap(w: &World) -> &MagicSnapshot {
    w.snapshot::<MagicSnapshot>().unwrap().1
}

fn reload(w: &World, threads: usize) -> World {
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut off = build(1, false);
    assert_eq!(off.load(&mut store).unwrap().kept_domains, vec![MAGIC_ID]);
    assert!(off.snapshot::<MagicSnapshot>().is_none());
    off.save(&mut store).unwrap();
    off.step().unwrap();
    let mut next = build(threads, true);
    next.load(&mut store).unwrap();
    assert_eq!(w.digest(), next.digest());
    next
}

use mw_magic::{
    Essence::{Flow, Rigid},
    CAULDRON_MS,
};

#[test]
fn partial_inputs_survive_wait_and_complete_once() {
    let play = |threads, steps: &[u64]| {
        let mut w = build(threads, true);
        assert!(w.handle("block", "base:essence_pot").is_some());
        run(&mut w, 1, "brew rigid 21").unwrap();
        run(&mut w, 1, "rite base:sample 3 1 4 500 rigid 8 flow 2").unwrap();
        w.advance(CAULDRON_MS).unwrap();
        assert_eq!(snap(&w).held[Rigid], 2);
        let r = snap(&w).ritual.as_ref().unwrap();
        assert!(r.at_ms.is_none());
        assert_eq!(r.missing[Rigid], 0);
        assert_eq!(r.missing[Flow], 2);
        let mut w = reload(&w, threads);
        run(&mut w, 1, "brew flow 4").unwrap();
        w.advance(CAULDRON_MS).unwrap();
        assert_eq!(snap(&w).held[Flow], 0);
        assert_eq!(
            snap(&w).ritual.as_ref().unwrap().at_ms,
            Some(CAULDRON_MS * 2 + 2500)
        );
        let mut w = reload(&w, threads);
        for &dt in steps {
            w.advance(dt).unwrap();
        }
        assert!(run(&mut w, 1, "collect base:sample").is_err());
        w.advance(1).unwrap();
        let mut w = reload(&w, threads);
        assert_eq!(snap(&w).ready["base:sample"], 1);
        run(&mut w, 1, "collect base:sample").unwrap();
        assert!(run(&mut w, 1, "collect base:sample").is_err());
        assert_eq!(w.step().unwrap().systems_run, 0);
        w.digest()
    };
    let expected = play(1, &[2499]);
    for threads in [2, 4, 8] {
        assert_eq!(play(threads, &[21, 78, 2400]), expected);
    }
}

#[test]
fn finished_brew_never_resets_an_active_timer() {
    let mut w = build(1, true);
    run(&mut w, 1, "brew rigid 40").unwrap();
    w.advance(CAULDRON_MS).unwrap();
    run(&mut w, 1, "rite base:sample 3 1 4 70000 rigid 10").unwrap();
    run(&mut w, 1, "brew rigid 20").unwrap();
    let mut w = reload(&w, 1);
    w.advance(CAULDRON_MS).unwrap();
    assert_eq!(snap(&w).held[Rigid], 20);
    assert_eq!(snap(&w).ritual.as_ref().unwrap().at_ms, Some(132000));
    w.advance(12000).unwrap();
    assert_eq!(snap(&w).ready["base:sample"], 1);
}

#[test]
fn reject_invalid_placements_and_overflow_before_reserving() {
    let mut w = build(1, true);
    run(&mut w, 1, "brew rigid 40").unwrap();
    assert!(run(&mut w, 1, "brew flow 2").is_err());
    w.advance(CAULDRON_MS).unwrap();
    for text in [
        "brew rigid 2",
        "brew rigid 0",
        "brew flow 2 flow 3",
        "brew flow 1 heat 1 silt 1 cast 1 ash 1 decay 100",
        "rite base:x 2 1 3 100 rigid 20",
        "rite base:x 3 1 5 100 rigid 20",
        "rite invalid 3 1 4 10 flow 1",
    ] {
        assert!(run(&mut w, 1, text).is_err());
    }
    assert_eq!(snap(&w).held[Rigid], 20);
}
