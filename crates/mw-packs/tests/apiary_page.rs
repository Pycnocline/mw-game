//! 蜂箱站点页：两种蜂箱各自的状态行与按钮，按钮对应的命令能被站点接受。
#![cfg(feature = "husbandry")]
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
    // 放入按钮只带物品名；装上后换成卸下按钮，卸下的模块回到产物仓。
    let mut op = 2;
    for (pos, kind, item, remove) in [
        (
            [1, 2, 3],
            "apiary_wood",
            "hive_frame_life",
            "hive_remove_frame_life",
        ),
        (
            [4, 2, 3],
            "apiary_industrial",
            "apiary_module_sieve",
            "hive_remove_module_sieve",
        ),
    ] {
        assert_eq!(describe_site(&w, pos).unwrap().kind, kind);
        let put = format!("put:{item}:1");
        assert!(site_action(&w, pos, &put).is_some(), "{kind} 缺放入按钮");
        let [x, y, z] = pos;
        op += 1;
        run(&mut w, op, &format!("store {x} {y} {z} {item} 1"));
        assert!(site_action(&w, pos, &put).is_none(), "装上后不再收");
        let a = site_action(&w, pos, remove).unwrap();
        op += 1;
        run(&mut w, op, &format!("{} {x} {y} {z} {}", a.op, a.args));
        assert!(site_action(&w, pos, &put).is_some(), "卸下后可再装");
    }
    let (_, views) = w.snapshot::<mw_mod_husbandry::ApiarySnapshot>().unwrap();
    let kept = |x| {
        let v = views.get(&mw_runtime::BlockPos::new(x, 2, 3)).unwrap();
        v.outputs.clone().into_keys().collect::<Vec<_>>()
    };
    assert_eq!(kept(4), ["base:apiary_module_sieve"], "模块退回");
    assert!(kept(1).is_empty(), "蜂框报废");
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
