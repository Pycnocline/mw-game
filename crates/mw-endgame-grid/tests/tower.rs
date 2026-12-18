//! 储能塔在真实电网里的位置：加层、拆层保护、耗尽与充满时刻。
use mw_endgame::vault_tower::{Eta, LayerError};
use mw_endgame_grid::TowerSite;
use mw_power::*;

fn port(seq: u32) -> Port {
    Port {
        node: 0,
        tier: 3,
        width: 4,
        seq,
    }
}

fn grid(source_out: Power) -> Grid {
    let mut g = Grid::new(GridSpec {
        nodes: 1,
        ..GridSpec::default()
    });
    let s = g.add_source(Source {
        port: port(1),
        kind: SourceKind::Free,
        priority: 1,
        max_output: 1000,
    });
    g.set_free_output(s, source_out);
    g
}

fn load(demand: Power) -> LoadReq {
    LoadReq {
        id: 0,
        port: port(100),
        min_tier: 0,
        demand,
    }
}

#[test]
fn discharge_eta_then_empty() {
    // 输入每秒 500，需求每秒 800，存量 90,000 单位：每秒净 −300，第 300 秒耗尽。
    let mut g = grid(500);
    let t = TowerSite::build(&mut g, port(9), 2, 90_000, ChargeMode::Any, 2);
    let loads = [load(800)];
    let a = g.dispatch(&loads);
    assert_eq!(t.eta(&g, &a), Eta::EmptyIn(300_000));
    g.advance(&a, 300_000);
    assert_eq!(t.stored_units(&g), 0);
    // 电网的负载是整批全有或全无：空仓后 800 的需求拿不到，500 的需求拿得到。
    assert_eq!(g.dispatch(&loads).loads[0].granted, 0);
    assert_eq!(g.dispatch(&[load(500)]).loads[0].granted, 500);
}

#[test]
fn charge_eta_and_full() {
    let mut g = grid(1000);
    let cap = 4_000_000_000u64;
    let t = TowerSite::build(&mut g, port(9), 2, cap - 30_000, ChargeMode::Any, 2);
    let a = g.dispatch(&[]);
    assert_eq!(t.eta(&g, &a), Eta::FullIn(30_000));
    g.advance(&a, 30_000);
    assert_eq!(t.stored_units(&g), cap);
    assert_eq!(t.eta(&g, &g.dispatch(&[])), Eta::Steady);
}

#[test]
fn layers_keep_energy_and_protect_removal() {
    let mut g = grid(0);
    let mut t = TowerSite::build(&mut g, port(9), 2, 4_000_000_000, ChargeMode::Any, 2);
    t.add_layer(&mut g).unwrap();
    assert_eq!(
        (t.layers(), t.capacity_units(), t.stored_units(&g)),
        (3, 16_000_000_000, 4_000_000_000)
    );
    g.set_stored(t.store(), 5_000_000_000 * 1000);
    assert_eq!(
        t.remove_layer(&mut g),
        Err(LayerError::Drain {
            units: 1_000_000_000
        })
    );
    assert_eq!(t.layers(), 3);
    g.set_stored(t.store(), 4_000_000_000 * 1000);
    t.remove_layer(&mut g).unwrap();
    assert_eq!((t.layers(), t.stored_units(&g)), (2, 4_000_000_000));
    assert_eq!(
        TowerSite::build(&mut g, port(9), 1, 0, ChargeMode::Any, 2).remove_layer(&mut g),
        Err(LayerError::AtMin)
    );
}
