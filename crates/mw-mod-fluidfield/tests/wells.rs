//! 同一条抽取记录覆盖来源闸门、底座命令、存档和停用。

use mw_fluidfield::{Ledger, LedgerSave, CYCLE_MS, RECOVER_MS};
use mw_machine::SourceGate;
use mw_mod_fluidfield::{sample_draw, FieldSnapshot, FluidfieldModule, Wells, FLUIDFIELD_ID};
use mw_runtime::{MemoryStore, ModuleSet, Persist, RawCmd, System, World, WorldConfig};
use std::collections::BTreeMap;

fn world(threads: usize, enabled: bool) -> World {
    let mut modules = ModuleSet::new();
    modules.add(FluidfieldModule);
    if !enabled {
        modules.disable(FLUIDFIELD_ID);
    }
    modules
        .build(WorldConfig {
            seed: 9,
            threads,
            tick_ms: 50,
        })
        .unwrap()
}

fn request(w: &World, op: u64) -> RawCmd {
    RawCmd {
        player: 1,
        op,
        target: FLUIDFIELD_ID.into(),
        expected_revision: w.revision(FLUIDFIELD_ID).unwrap(),
        payload: sample_draw(9),
    }
}

#[test]
fn desktop_and_runtime_share_the_cycle_and_restore_leftovers() {
    let mut w = world(1, true);
    assert!(w.handle("block", "base:pump_rig_t1").is_some());
    let req = request(&w, 1);
    let first = w.submit(req.clone()).unwrap();
    assert_eq!(first.output, 100u32.to_le_bytes());
    assert_eq!(w.submit(req.clone()).unwrap(), first);
    let p = w.snapshot::<FieldSnapshot>().unwrap().1.pumps[0].clone();
    assert_eq!(p.owed, p.field.rate - 100);
    assert_eq!(p.reserve, p.field.reserve - p.field.rate);
    let names = BTreeMap::from([(7, p.field.fluid.clone())]);
    let mut gate = Wells::new(9, names.clone());
    assert_eq!(gate.draw(p.pos, 7, 100), 100);
    assert_eq!(gate.snapshot(), *w.snapshot::<FieldSnapshot>().unwrap().1);
    let mut bytes = MemoryStore::default();
    w.advance(4321).unwrap();
    w.save(&mut bytes).unwrap();
    let mut back = world(2, true);
    back.load(&mut bytes).unwrap();
    assert_eq!(w.digest(), back.digest());
    assert_eq!(back.submit(req).unwrap(), first);
    let mut desktop = Wells::new(9, names);
    desktop.load(&gate.save()).unwrap();
    let mut req = request(&back, 2);
    req.payload = String::from_utf8(req.payload)
        .unwrap()
        .replace(" 100", " 100000")
        .into_bytes();
    let got = desktop.draw(p.pos, 7, 100000);
    assert_eq!(got, p.owed);
    assert_eq!(back.submit(req.clone()).unwrap().output, got.to_le_bytes());
    req.op += 1;
    req.expected_revision += 1;
    let digest = back.digest();
    assert!(back.submit(req.clone()).is_err());
    assert_eq!(back.digest(), digest);
    back.advance(CYCLE_MS - 4321).unwrap();
    desktop.advance(CYCLE_MS);
    assert_eq!(
        back.submit(req).unwrap().output,
        desktop.draw(p.pos, 7, 100000).to_le_bytes()
    );
    assert_eq!(
        *back.snapshot::<FieldSnapshot>().unwrap().1,
        desktop.snapshot()
    );
}

#[test]
fn same_digest_across_segments_threads_and_recovery_boundary() {
    let run = |threads: usize, segments: &[u64]| {
        let mut w = world(threads, true);
        w.advance(7).unwrap();
        w.submit(request(&w, 1)).unwrap();
        for ms in segments {
            w.advance(*ms).unwrap();
        }
        let p = &w.snapshot::<FieldSnapshot>().unwrap().1.pumps[0];
        assert_eq!(p.reserve, p.field.reserve - p.field.rate);
        w.advance(1).unwrap();
        let p = &w.snapshot::<FieldSnapshot>().unwrap().1.pumps[0];
        assert_eq!(p.reserve, p.field.reserve);
        assert_eq!(w.advance(1000).unwrap().systems_run, 0);
        w.digest()
    };
    let expected = run(1, &[RECOVER_MS - 1]);
    for threads in [2, 4, 8] {
        assert_eq!(expected, run(threads, &[5, 10_008, RECOVER_MS - 10_014]));
    }
}

#[test]
fn disabled_domain_survives_and_malformed_saves_are_atomic() {
    let mut w = world(1, true);
    w.submit(request(&w, 1)).unwrap();
    let mut bytes = MemoryStore::default();
    w.save(&mut bytes).unwrap();
    let mut disabled = world(2, false);
    assert_eq!(
        disabled.load(&mut bytes).unwrap().kept_domains,
        vec![FLUIDFIELD_ID]
    );
    assert!(disabled.snapshot::<FieldSnapshot>().is_none());
    disabled.advance(10).unwrap();
    disabled.save(&mut bytes).unwrap();
    let mut reopened = world(1, true);
    reopened.load(&mut bytes).unwrap();
    assert_eq!(
        w.snapshot::<FieldSnapshot>(),
        reopened.snapshot::<FieldSnapshot>()
    );
    let mut state = Wells::new(9, BTreeMap::new());
    state.command(0, &sample_draw(9)).unwrap();
    let good = state.save();
    assert!(state.restore(2, &good).is_err());
    assert!(state.load(&good[..good.len() - 1]).is_err());
    assert_eq!(state.save(), good);
    assert!(Wells::new(7, BTreeMap::new()).load(&good).is_err());
    let mut old = Ledger::new();
    let field = &state.snapshot().pumps[0].field;
    old.draw(field);
    state.load(&LedgerSave(&mut old).save_state()).unwrap();
    assert!(state.snapshot().pumps.is_empty());
    assert!(state.command(0, &sample_draw(9)).is_ok());
    assert!(state.snapshot().pumps[0].reserve < field.reserve - field.rate);
}
