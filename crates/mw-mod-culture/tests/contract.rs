//! 验证命令去重、快照、跨线程分段时间和禁用恢复。
use mw_mod_culture::{CultureModule, CultureSnapshot, CULTURE_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(CultureModule)
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap()
}
fn run(w: &mut World, op: u64, cmd: &str) -> bool {
    let c = RawCmd {
        target: CULTURE_ID.into(),
        player: 1,
        op,
        expected_revision: w.snapshot::<CultureSnapshot>().unwrap().0,
        payload: cmd.as_bytes().to_vec(),
    };
    let Ok(r) = w.submit(c.clone()) else {
        return false;
    };
    assert_eq!(w.submit(c).unwrap(), r);
    true
}
fn snap(w: &World) -> &CultureView {
    &w.snapshot::<CultureSnapshot>().unwrap().1[&mw_runtime::BlockPos::new(0, 0, 0)]
}
fn compare(commands: &[&str], split: u64, end: u64) -> World {
    let mut first: Option<World> = None;
    for threads in [1, 2, 4, 8] {
        let mut w = world(threads);
        for (i, cmd) in commands.iter().enumerate() {
            assert!(run(&mut w, i as u64 + 1, cmd), "{cmd}");
        }
        if threads == 1 {
            w.advance(end).unwrap();
        } else {
            w.advance(split).unwrap();
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut off = ModuleSet::new()
                .add(CultureModule)
                .disable(CULTURE_ID)
                .build(WorldConfig::default())
                .unwrap();
            off.load(&mut store).unwrap();
            off.save(&mut store).unwrap();
            off.step().unwrap();
            let mut b = world(threads);
            b.load(&mut store).unwrap();
            assert_eq!(w.digest(), b.digest());
            b.advance(end - split).unwrap();
            w = b;
        }
        if let Some(reference) = &first {
            assert_eq!(w.digest(), reference.digest());
        } else {
            first = Some(w);
        }
    }
    first.unwrap()
}
use mw_mod_culture::CultureView;
#[test]
fn vat_and_sample_then_inject() {
    let mut w = compare(
        &[
            "place 0 0 0",
            "inoculate 0 0 0 yeast",
            "stock 0 0 0 fruit_puree 40",
            "stock 0 0 0 water 40",
            "stock 0 0 0 fluid_extract 120",
            "sample 0 0 0 field steady t1 work",
        ],
        15321,
        180000,
    );
    assert_eq!(snap(&w).bank, (1, 9));
    assert_eq!(snap(&w).colony, 160);
    assert_eq!(snap(&w).stock["ethanol"], 2);
    assert_eq!(snap(&w).stock["water"], 20);
    assert!(!snap(&w).stock.contains_key("fluid_extract"));
    let before = w.digest();
    assert!(!run(&mut w, 7, "inject 0 0 0 shade slow t0 work keen"));
    assert_eq!(before, w.digest());
    assert!(run(&mut w, 8, "inject 0 0 0 shade slow t0 work steady"));
    assert!(snap(&w).lab_stall.is_some());
    assert!(run(&mut w, 9, "stock 0 0 0 carrier 60"));
    w.advance(60000).unwrap();
    assert_eq!(snap(&w).genomes[0].genes[1].first, 1);
}
#[test]
fn pause_does_not_double_charge() {
    let mut w = world(1);
    for (i, c) in [
        "place 0 0 0",
        "stock 0 0 0 mutagen 120",
        "mutagen 0 0 0 field slow t0 shade steady t1",
    ]
    .iter()
    .enumerate()
    {
        assert!(run(&mut w, i as u64 + 1, c));
    }
    w.advance(4123).unwrap();
    assert!(run(&mut w, 4, "power 0 0 0 32 0"));
    w.advance(140000).unwrap();
    assert!(snap(&w).busy);
    assert!(snap(&w).stock.is_empty());
    assert!(run(&mut w, 5, "power 0 0 0 32 64"));
    w.advance(115876).unwrap();
    assert!(snap(&w).busy);
    w.advance(1).unwrap();
    assert_eq!(snap(&w).genomes[0].genes[0].first, 2);
    assert_eq!(snap(&w).energy, 64 * 120000);
}
