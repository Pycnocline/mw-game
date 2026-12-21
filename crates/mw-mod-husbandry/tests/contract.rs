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
fn apiary_run(cmds: &[&str], ms: u64) -> World {
    let mut w = world(1);
    for (i, c) in cmds.iter().enumerate() {
        assert!(run(&mut w, i as u64 + 1, c), "{c}");
    }
    w.advance(ms).unwrap();
    w
}
#[test]
fn apiary_sieve_triples_pollen_and_costs_two_more_watts() {
    // 周期 20 秒，原野蜂每周期 0.4 件蜂巢：五周期 2 件。花粉团每周期 0.2 件，装筛粉后 0.6 件：五周期 1 件与 3 件。
    let base = apiary_run(&["apiary power 8", "apiary queen field field"], 100_000);
    assert_eq!(snap(&base).outputs["base:comb_field"], 2);
    assert_eq!(snap(&base).outputs["base:pollen_cluster"], 1);
    let sieve = apiary_run(
        &[
            "apiary power 10",
            "apiary module add sieve",
            "apiary queen field field",
        ],
        100_000,
    );
    assert_eq!(snap(&sieve).outputs["base:pollen_cluster"], 3);
    assert_eq!(snap(&sieve).apiary.need_w, 10);
    // 功率差 1 瓦：整座蜂场停摆，什么也不产。
    let short = apiary_run(
        &[
            "apiary power 9",
            "apiary module add sieve",
            "apiary queen field field",
        ],
        100_000,
    );
    assert!(snap(&short).outputs.is_empty());
}
#[test]
fn apiary_modules_are_exclusive_and_pollination_is_a_readout() {
    let mut w = world(1);
    assert!(run(&mut w, 1, "apiary module add mutate"));
    assert!(!run(&mut w, 2, "apiary module add stable"));
    assert!(!run(&mut w, 3, "apiary module add mutate"));
    assert!(!run(&mut w, 4, "apiary module add bogus"));
    assert_eq!(snap(&w).apiary.pollinate, (6, 800));
    assert!(run(&mut w, 5, "apiary module add pollinate"));
    assert_eq!(snap(&w).apiary.pollinate, (12, 1600));
    assert_eq!(snap(&w).apiary.need_w, 8 + 6 + 4);
    assert!(run(&mut w, 6, "apiary module remove pollinate"));
    assert_eq!(snap(&w).apiary.pollinate, (6, 800));
}
#[test]
fn apiary_state_survives_save_and_reload_mid_cycle() {
    let mut a = apiary_run(
        &[
            "apiary power 10",
            "apiary module add sieve",
            "apiary queen field field",
        ],
        50_000,
    );
    let mut store = MemoryStore::default();
    a.save(&mut store).unwrap();
    let mut b = world(1);
    b.load(&mut store).unwrap();
    assert_eq!(a.digest(), b.digest());
    a.advance(50_000).unwrap();
    b.advance(50_000).unwrap();
    assert_eq!(a.digest(), b.digest());
    assert_eq!(snap(&b).outputs["base:pollen_cluster"], 3);
    assert_eq!(snap(&b).apiary.modules, ["base:apiary_module_sieve"]);
}
#[test]
fn life_and_yield_frames_extend_the_queen_and_add_a_fifth_of_the_comb() {
    // 原野蜂每周期 0.4 件蜂巢，寿命 12 周期；延寿蜂框 +4 周期共 16 周期，增产蜂框每周期再加 0.08 件。
    // 基础 16 × 0.4 = 6.4，取 6；增产 16 × 0.08 = 1.28，取 1；合计 7。
    let w = apiary_run(
        &["frame add life", "frame add yield", "queen field field"],
        320_000,
    );
    assert_eq!(snap(&w).outputs["base:comb_field"], 7);
    assert_eq!(snap(&w).life, 0);
    // 没有蜂框：12 周期，4.8 取 4。
    let plain = apiary_run(&["queen field field"], 320_000);
    assert_eq!(snap(&plain).outputs["base:comb_field"], 4);
}
#[test]
fn climate_frame_rescues_an_out_of_window_hive_and_stepping_does_not_matter() {
    // 原野蜂中心为温 2、湿 1，容忍 1；温 4 超窗口停摆，调温蜂框 −1 平移到温 3 后可产。
    let cmds = [
        "site climate 4 1",
        "frame add climate -1",
        "queen field field",
    ];
    let one = apiary_run(&cmds, 100_000);
    assert_eq!(snap(&one).outputs["base:comb_field"], 2);
    let mut many = apiary_run(&cmds, 0);
    for _ in 0..5 {
        many.advance(20_000).unwrap();
    }
    assert_eq!(one.digest(), many.digest());
    assert!(
        apiary_run(&["site climate 4 1", "queen field field"], 100_000)
            .snapshot::<HusbandrySnapshot>()
            .unwrap()
            .1
            .outputs
            .is_empty()
    );
    let mut bad = world(1);
    assert!(!run(&mut bad, 1, "frame add bogus"));
    assert!(run(&mut bad, 2, "frame add life"));
    assert!(!run(&mut bad, 3, "frame add life"));
    assert!(run(&mut bad, 4, "frame remove life"));
    assert!(!run(&mut bad, 5, "frame remove life"));
}
