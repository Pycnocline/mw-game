//! 推迟拓扑重算的一批编辑，应与逐条重算得到同一电网。
use mw_power::*;

fn port(node: usize, tier: u8, seq: u32) -> Port {
    Port {
        node,
        tier,
        width: 1,
        seq,
    }
}

fn cable(a: usize) -> Link {
    Link {
        a,
        b: a + 1,
        kind: LinkKind::Cable { rated_tier: 2 },
        capacity: 90,
    }
}

fn edit(g: &mut Grid) {
    for seq in 0..6 {
        let i = g.add_source(Source {
            port: port(seq as usize, 1 + (seq / 3) as u8, seq),
            kind: SourceKind::Fuel,
            priority: 1,
            max_output: 30,
        });
        g.add_fuel(i, 1_000 + u64::from(seq));
    }
    let store = g.add_store(Store {
        port: port(5, 1, 9),
        capacity: 500,
        leak: 0,
        charge: ChargeMode::Any,
        priority: 2,
        shared: None,
    });
    g.set_stored(store, 77);
    assert_eq!(g.retire_source(0), 1_000);
    g.set_network(8, vec![cable(0), cable(1), cable(3), cable(4), cable(6)]);
    g.set_terminal_nodes(&[(1, 6), (2, 1)], &[(0, 7)]);
}

fn same(a: &Grid, b: &Grid) {
    let (x, y) = (a.topology(), b.topology());
    assert_eq!(x.segment_of, y.segment_of);
    assert_eq!(x.segment_tier, y.segment_tier);
    assert_eq!(x.source_status, y.source_status);
    assert_eq!(x.store_status, y.store_status);
    let load = LoadReq {
        id: 0,
        port: port(1, 2, 0),
        min_tier: 0,
        demand: 20,
    };
    assert_eq!(a.dispatch(&[load]), b.dispatch(&[load]));
}

#[test]
fn a_deferred_batch_matches_edits_settled_one_by_one() {
    let (mut one, mut batch) = (
        Grid::new(GridSpec::default()),
        Grid::new(GridSpec::default()),
    );
    edit(&mut one);
    batch.defer_topology();
    batch.defer_topology();
    edit(&mut batch);
    batch.finish_topology();
    same(&one, &batch);
    // 结束后恢复逐条重算。
    one.set_source_node(3, 0);
    batch.set_source_node(3, 0);
    same(&one, &batch);
}

#[test]
fn an_empty_batch_keeps_the_layout_and_an_edited_one_replaces_it() {
    let mut g = Grid::new(GridSpec::default());
    let before = g.layout_token();
    g.defer_topology();
    g.finish_topology();
    g.finish_topology();
    assert!(g.same_layout(&before));
    g.defer_topology();
    g.set_network(2, vec![cable(0)]);
    g.finish_topology();
    assert!(!g.same_layout(&before));
    assert_eq!(g.topology().segment_of, [0, 0]);
}

#[test]
fn emptying_a_tank_revokes_the_settled_supply() {
    let mut g = Grid::new(GridSpec::default());
    edit(&mut g);
    let token = g.supply_token();
    assert_eq!(g.take_fuel(0), 0);
    assert!(g.same_supply(&token));
    assert_eq!(g.take_fuel(1), 1_001);
    assert!(!g.same_supply(&token));
}

#[test]
fn slot_edits_are_refused_while_a_batch_is_open() {
    let mut g = Grid::new(GridSpec::default());
    g.set_network(3, vec![cable(0), cable(1)]);
    g.defer_topology();
    assert!(!g.unplug_cable_block(1, [0, 1]));
    g.finish_topology();
    assert!(g.unplug_cable_block(1, [0, 1]));
    g.defer_topology();
    assert!(!g.restore_cable_block(1, [0, 1]));
    g.finish_topology();
    assert!(g.restore_cable_block(1, [0, 1]));
}
