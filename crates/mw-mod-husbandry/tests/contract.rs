//! 模拟舱十周期与牧场验收。三条线共用收集仓，但各自的预留不能被其他产物抢走。
use mw_mod_husbandry::{HusbandryModule, HusbandrySnapshot, HUSBANDRY_ID};
use mw_runtime::{MemoryStore, ModuleSet, RawCmd, World, WorldConfig};

fn world(threads: usize) -> World {
    ModuleSet::new()
        .add(HusbandryModule)
        .build(WorldConfig {
            threads,
            ..Default::default()
        })
        .unwrap()
}
fn run(w: &mut World, op: u64, cmd: &str) -> bool {
    let c = RawCmd {
        target: HUSBANDRY_ID.into(),
        player: 1,
        op,
        expected_revision: w.snapshot::<HusbandrySnapshot>().unwrap().0,
        payload: cmd.as_bytes().to_vec(),
    };
    let Ok(r) = w.submit(c.clone()) else {
        return false;
    };
    assert_eq!(w.submit(c).unwrap(), r);
    true
}
fn snap(w: &World) -> &HusbandrySnapshot {
    w.snapshot::<HusbandrySnapshot>().unwrap().1
}
#[test]
fn periods_survive_thread_count_and_reload() {
    let mut base = None;
    for threads in [1, 2, 4, 8] {
        let mut w = world(threads);
        for (i, line) in [
            "queen field shade",
            "adult dairy",
            "feed 360",
            "pod 128 300",
        ]
        .iter()
        .enumerate()
        {
            assert!(run(&mut w, i as u64 + 1, line));
        }
        if threads == 1 {
            w.advance(300000).unwrap();
        } else {
            w.advance(145000).unwrap();
            let mut store = MemoryStore::default();
            w.save(&mut store).unwrap();
            let mut off = ModuleSet::new()
                .add(HusbandryModule)
                .disable(HUSBANDRY_ID)
                .build(WorldConfig::default())
                .unwrap();
            off.load(&mut store).unwrap();
            off.save(&mut store).unwrap();
            off.step().unwrap();
            let mut b = world(threads);
            b.load(&mut store).unwrap();
            assert_eq!(w.digest(), b.digest());
            b.advance(155000).unwrap();
            w = b;
        }
        let s = snap(&w);
        assert_eq!(s.medium, 0);
        assert_eq!(s.energy, 38_400_000);
        assert_eq!(s.outputs["base:bone_shard"], 15);
        assert_eq!(s.outputs["base:silk_thread"], 6);
        assert!(!s.outputs.contains_key("base:bone_crown"));
        assert_eq!(s.outputs["base:milk"], 1);
        assert_eq!(s.outputs["base:comb_field"], 4);
        assert_eq!(s.offspring.len(), 3);
        assert_eq!(*base.get_or_insert(w.digest()), w.digest());
        assert!(run(&mut w, 5, "breed"));
        w.advance(900000).unwrap();
        assert_eq!(snap(&w).outputs["base:milk"], 3);
    }
}
#[test]
fn shared_capacity_and_power_cut_preserve_paid_medium() {
    let mut w = world(1);
    for (i, cmd) in ["capacity 1", "adult dairy", "feed 120", "pod 128 30"]
        .iter()
        .enumerate()
    {
        assert!(run(&mut w, i as u64 + 1, cmd));
    }
    assert_eq!(snap(&w).free, 0);
    w.advance(300000).unwrap();
    assert_eq!(snap(&w).medium, 0);
    assert_eq!(snap(&w).outputs.len(), 1);
    assert!(run(&mut w, 5, "take base:milk 1"));
    w.advance(15000).unwrap();
    assert!(run(&mut w, 6, "pod 0 0"));
    w.advance(10000).unwrap();
    assert_eq!(snap(&w).progress, 15000);
    assert!(run(&mut w, 7, "pod 128 0"));
    w.advance(15000).unwrap();
    assert_eq!(snap(&w).outputs["base:bone_shard"], 1);
    let before = w.digest();
    assert!(!run(&mut w, 8, "capacity 0"));
    assert_eq!(w.digest(), before);
}
#[test]
fn late_comb_mutation_needs_site_and_pays_the_tank() {
    // 场地命令越界或含非法标识时拒绝；带场地与储罐的八周期在线程数与重载下摘要一致。
    let mut w = world(1);
    for (i, cmd) in ["site climate 3 1", "queen field nectar"]
        .iter()
        .enumerate()
    {
        assert!(run(&mut w, i as u64 + 1, cmd));
    }
    assert!(!run(&mut w, 3, "site climate 5 1"));
    assert!(!run(&mut w, 4, "site near not valid"));
    assert!(run(&mut w, 5, "tank base:fluid_ethanol 2000000"));
    assert!(run(&mut w, 6, "site near base:composter"));
    let a = {
        w.advance(20_000 * 8).unwrap();
        w.digest()
    };
    let mut w2 = world(4);
    for (i, cmd) in [
        "site climate 3 1",
        "queen field nectar",
        "tank base:fluid_ethanol 2000000",
        "site near base:composter",
    ]
    .iter()
    .enumerate()
    {
        assert!(run(&mut w2, i as u64 + 1, cmd));
    }
    w2.advance(20_000 * 8).unwrap();
    assert_eq!(a, w2.digest());
}
