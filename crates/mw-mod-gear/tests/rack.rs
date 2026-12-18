//! 验证命令去重、快照、跨线程分段时间和禁用恢复。
use mw_mod_gear::{GearModule, RackSnapshot, GEAR_ID, RACK_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(GearModule)
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap()
}
fn run(w: &mut World, op: u64, cmd: &str) -> bool {
    let c = RawCmd {
        target: RACK_ID.into(),
        player: 1,
        op,
        expected_revision: w.snapshot::<RackSnapshot>().unwrap().0,
        payload: cmd.as_bytes().to_vec(),
    };
    let Ok(r) = w.submit(c.clone()) else {
        return false;
    };
    assert_eq!(w.submit(c).unwrap(), r);
    true
}
fn snap(w: &World) -> &GearView {
    &w.snapshot::<RackSnapshot>().unwrap().1[&mw_runtime::BlockPos::new(0, 0, 0)]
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
                .add(GearModule)
                .disable(GEAR_ID)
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
use mw_mod_gear::GearView;
#[test]
fn occupation_and_pack_survive_reload() {
    let mut w = compare(
        &[
            "place 0 0 0",
            "melt 0 0 0 iron 5",
            "assemble 0 0 0 pickaxe iron iron iron",
            "mine 0 0 0 2 30",
            "fill 0 0 0 1 fuel 1800",
        ],
        3197,
        6000,
    );
    let g = snap(&w);
    assert_eq!(g.mined, 1);
    assert_eq!(g.tool.as_ref().unwrap().wear, 1);
    assert_eq!(g.molten["iron"], 120);
    assert!(run(&mut w, 10, "refuel 0 0 0 1"));
    assert_eq!(
        snap(&w).expedition.tank(1),
        Some((mw_wear::Liquid::Fuel, 800))
    );
    assert!(!run(&mut w, 11, "refuel 0 0 0 1"));
    assert!(run(&mut w, 13, "repair 0 0 0 5"));
    assert_eq!(snap(&w).tool.as_ref().unwrap().wear, 0);
    assert!(snap(&w).molten.is_empty());
}
#[test]
fn invalid_cast_is_atomic_broken_tool_is_retained() {
    let mut w = world(1);
    assert!(run(&mut w, 1, "place 0 0 0"));
    assert!(run(&mut w, 2, "melt 0 0 0 wood 3"));
    let hash = w.digest();
    assert!(!run(&mut w, 3, "assemble 0 0 0 pickaxe wood wood wood"));
    assert_eq!(hash, w.digest());
    assert!(run(&mut w, 4, "melt 0 0 0 wood 1"));
    assert!(run(&mut w, 5, "assemble 0 0 0 pickaxe wood wood wood"));
    assert!(!run(&mut w, 6, "mine 0 0 0 1 1"));
    for i in 0..60 {
        assert!(run(&mut w, i + 7, "mine 0 0 0 0 1"));
        w.advance(500).unwrap();
    }
    assert_eq!(snap(&w).tool.as_ref().unwrap().wear, 60);
    assert!(!run(&mut w, 67, "mine 0 0 0 0 1"));
}
