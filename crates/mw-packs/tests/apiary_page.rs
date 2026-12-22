//! 蜂箱站点页：两种蜂箱各自的状态行与按钮，按钮对应的命令能被站点接受。
use mw_packs::{describe_site, pack_sites, site_action};
use mw_runtime::{RawCmd, World, WorldConfig};

fn world() -> World {
    pack_sites().modules.build(WorldConfig::default()).unwrap()
}

fn run(w: &mut World, op: u64, text: &str) {
    let target = mw_mod_husbandry::APIARY_SITES_ID;
    w.submit(RawCmd {
        player: 1,
        op,
        expected_revision: w.revision(target).unwrap(),
        target: target.into(),
        payload: text.as_bytes().to_vec(),
    })
    .unwrap();
}

#[test]
fn both_hives_show_their_page_and_every_toggle_runs() {
    let mut w = world();
    run(&mut w, 1, "place 1 2 3 wood");
    run(&mut w, 2, "place 4 2 3 industrial");
    let mut op = 2;
    for (pos, kind, keys) in [
        (
            [1, 2, 3],
            "apiary_wood",
            ["hive_add_frame_life", "hive_remove_frame_life"],
        ),
        (
            [4, 2, 3],
            "apiary_industrial",
            ["hive_add_module_sieve", "hive_remove_module_sieve"],
        ),
    ] {
        assert_eq!(describe_site(&w, pos).unwrap().kind, kind);
        for key in keys {
            let a = site_action(&w, pos, key).unwrap_or_else(|| panic!("{kind} 缺按钮 {key}"));
            op += 1;
            let [x, y, z] = pos;
            run(
                &mut w,
                op,
                format!("{} {x} {y} {z} {}", a.op, a.args).trim_end(),
            );
        }
        assert!(
            site_action(&w, pos, keys[0]).is_some(),
            "装卸一轮后回到可装"
        );
    }
    assert!(describe_site(&w, [9, 9, 9]).is_none());
}

#[test]
fn an_industrial_hive_asks_for_power_and_ships_its_combs() {
    use mw_runtime::sites::power_link::Powered;
    use mw_runtime::sites::world_link::Stocked;
    let mut w = world();
    run(&mut w, 1, "place 4 2 3 industrial");
    let view = |w: &World| {
        let (_, v) = w.snapshot::<mw_mod_husbandry::ApiarySnapshot>().unwrap();
        v.get(&mw_runtime::BlockPos::new(4, 2, 3)).unwrap().clone()
    };
    assert_eq!(view(&w).demand_per_s(), 0, "没有蜂王不要电");
    run(&mut w, 2, "apiary 4 2 3 queen field field");
    assert!(view(&w).demand_per_s() > 0 && !view(&w).powered());
    run(&mut w, 3, "power 4 2 3 1");
    assert!(view(&w).powered());
    w.advance(100_000).unwrap();
    // 原野蜂每周期 20 秒出 0.4 件蜂巢：100 秒 5 周期，整 2 件；花粉团每周期 0.2 个，整 1 个。
    let got = view(&w).stock();
    assert_eq!(
        got,
        [("comb_field".into(), 2), ("pollen_cluster".into(), 1)]
    );
    run(&mut w, 4, "unload 4 2 3 comb_field 2");
    assert_eq!(view(&w).stock(), [("pollen_cluster".into(), 1)]);
}
