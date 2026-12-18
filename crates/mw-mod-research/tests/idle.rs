//! 默认研究图在零算力、重载和错误命令后的进度保护。
use mw_mod_research::{ResearchModule, ResearchSnapshot, RESEARCH_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world() -> World {
    ModuleSet::new()
        .add(ResearchModule)
        .build(WorldConfig::default())
        .unwrap()
}
fn cmd(w: &World, op: u64, text: &str) -> RawCmd {
    RawCmd {
        target: RESEARCH_ID.into(),
        player: 1,
        op,
        payload: text.as_bytes().to_vec(),
        expected_revision: w.revision(RESEARCH_ID).unwrap(),
    }
}
fn view(w: &World) -> &ResearchSnapshot {
    w.snapshot::<ResearchSnapshot>().unwrap().1
}
fn queued() -> World {
    let mut w = world();
    for (op, text) in [
        "material_add control_board_t1 1",
        "tier_set 3",
        "enqueue 1 research.press_t3",
    ]
    .iter()
    .enumerate()
    {
        w.submit(cmd(&w, op as u64, text)).unwrap();
    }
    w
}

#[test]
fn no_retroactive_compute_after_sleep_and_reload() {
    let mut w = queued();
    w.advance(10_033).unwrap();
    assert_eq!(view(&w).active_jobs[0].progress_milli, 0);
    let mut store = MemoryStore::default();
    w.save(&mut store).unwrap();
    let mut resumed = world();
    resumed.load(&mut store).unwrap();
    for mut w in [w, resumed] {
        let c = cmd(&w, 3, "compute_set 100");
        assert_eq!(w.submit(c.clone()).unwrap(), w.submit(c).unwrap());
        w.advance(17).unwrap();
        assert_eq!(view(&w).active_jobs[0].progress_milli, 1700);
    }
}

#[test]
fn finished_unlocks_survive_graph_override_attempts() {
    let mut w = queued();
    w.submit(cmd(&w, 3, "compute_set 6000")).unwrap();
    w.advance(1000).unwrap();
    let before = w.digest();
    assert_eq!(view(&w).done, ["research.press_t3"]);
    assert!(w
        .submit(cmd(&w, 4, "graph_load other|其他|1|-|-|r|0"))
        .is_err());
    assert_eq!(before, w.digest());
    assert_eq!(view(&w).done, ["research.press_t3"]);
}

#[test]
fn rejected_idle_command_preserves_persisted_clock() {
    let mut w = world();
    w.advance(5001).unwrap();
    let before = w.digest();
    assert!(w.submit(cmd(&w, 0, "tier_set 8")).is_err());
    assert_eq!(before, w.digest());
    assert_eq!(view(&w).now_ms, 0);
}

#[test]
fn in_progress_and_completed_research_never_consume_a_second_sample() {
    let mut w = queued();
    w.submit(cmd(&w, 3, "material_add control_board_t1 1"))
        .unwrap();
    let before = w.digest();
    assert!(w.submit(cmd(&w, 4, "enqueue 2 research.press_t3")).is_err());
    assert_eq!(before, w.digest());
    w.submit(cmd(&w, 5, "compute_set 6000")).unwrap();
    w.advance(1000).unwrap();
    let before = w.digest();
    assert!(w.submit(cmd(&w, 6, "enqueue 2 research.press_t3")).is_err());
    assert!(w
        .submit(cmd(&w, 7, "material_add control_board_t1 4294967295"))
        .is_err());
    assert_eq!(before, w.digest());
    assert_eq!(view(&w).materials, [("control_board_t1".to_owned(), 1)]);
}
