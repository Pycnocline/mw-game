//! Terminal lists and compiled machine bindings must track the same physical devices.

use mw_machine::{Mode, Plant, Recipe};
use mw_mod_machine::{AllocStrategy, MachineSystem};
use mw_power::{Grid, GridSpec, Link, LinkKind, Port, Source, SourceKind};
use mw_runtime::System;
use mw_world::{coord, BlockPos};
use std::collections::BTreeMap;
use std::sync::Arc;

fn pos(x: i32) -> BlockPos {
    BlockPos::new(coord(x), 210, -32)
}

fn command(system: &mut MachineSystem, text: &str) {
    system
        .command(system.circuit_time(), text.as_bytes())
        .unwrap();
}

fn workshop() -> MachineSystem {
    let mut system = MachineSystem::empty(AllocStrategy::Flow);
    command(&mut system, "place_machine 5 210 -32 1 1 100");
    command(&mut system, "place_machine -17 210 -32 1 1 100");
    system
}

#[test]
fn only_terminal_changes_and_loads_replace_the_shared_positions() {
    let mut system = workshop();
    let before = system.shared_terminals();
    assert_eq!(before.as_ref(), [pos(-17), pos(5)]);
    command(&mut system, "insert 5 210 -32 1 8");
    command(&mut system, "place_rack 42 210 -32 2 500");
    assert!(Arc::ptr_eq(&before, &system.shared_terminals()));
    command(&mut system, "place_furnace 0 210 -32 40 1 1500 1000 20");
    let with_heat = system.shared_terminals();
    assert_eq!(with_heat.as_ref(), [pos(-17), pos(5), pos(0)]);
    assert_eq!(system.terminals(), with_heat.as_ref());
    command(&mut system, "remove_machine 5 210 -32");
    assert_eq!(system.shared_terminals().as_ref(), [pos(-17), pos(0)]);
    command(&mut system, "place_machine 5 210 -32 1 1 100");
    let rebuilt = system.shared_terminals();
    assert_eq!(with_heat, rebuilt);
    assert!(!Arc::ptr_eq(&with_heat, &rebuilt));
    let mut restored = system.restore(system.version(), &system.save()).unwrap();
    let loaded = restored.shared_terminals();
    assert_eq!(rebuilt, loaded);
    assert!(!Arc::ptr_eq(&rebuilt, &loaded));
}

fn physical_grid() -> Grid {
    let mut grid = Grid::new(GridSpec {
        nodes: 4,
        links: (1..=3)
            .map(|b| Link {
                a: 0,
                b,
                kind: LinkKind::Cable { rated_tier: 1 },
                capacity: 100,
            })
            .collect(),
        sources: vec![Source {
            port: Port {
                node: 0,
                tier: 1,
                width: 4,
                seq: 1,
            },
            priority: 0,
            max_output: 100,
            kind: SourceKind::Free,
        }],
        stores: vec![],
    });
    grid.set_free_output(0, 100);
    grid
}

fn start(plant: &mut Plant, id: usize) {
    let mut press = plant.machine_mut(id);
    press.input.insert(1, 10);
    let recipe = Recipe {
        id: 3,
        min_tier: 1,
        inputs: vec![(1, 1)],
        outputs: vec![(2, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 10_000,
            power: 20,
        }],
    };
    press.set_order(recipe, 10, 0).unwrap();
}

fn check(
    [reference, actual]: &mut [MachineSystem; 2],
    now: u64,
    nodes: &Arc<BTreeMap<BlockPos, usize>>,
    install: Option<usize>,
    links: [u64; 3],
) {
    let run = |plant: &mut Plant| {
        *plant.grid_mut() = physical_grid();
        if let Some(id) = install {
            start(plant, id);
        }
        plant.advance_to(now).unwrap();
        assert_eq!(plant.flows().link_used, links);
    };
    reference.settle_circuit(now, nodes, run);
    actual.settle_shared_circuit(now, nodes, run);
    let view = actual.snapshot();
    assert_eq!(view, reference.snapshot());
    assert_eq!(actual.save(), reference.save());
    assert_eq!(view.power_available, 60);
    assert_eq!(view.power_granted, 60);
    assert_eq!(view.furnaces[0].energy_used, now * 40);
    assert_eq!(view.racks[0].cooled, if now >= 500 { 2 } else { 0 });
}

#[test]
fn shared_bindings_survive_repeated_ticks_but_not_changed_nodes_or_reused_positions() {
    let mut pair = [workshop(), workshop()];
    for system in &mut pair {
        command(system, "place_furnace 0 210 -32 40 1 1500 1000 20");
        command(system, "furnace_bricks 0 210 -32 1");
        command(system, "furnace_order 0 210 -32 1 1500");
        command(system, "place_rack 42 210 -32 2 500");
        command(system, "rack_put 42 210 -32 2");
    }
    // The first machine installed sorts last. The furnace lies between the two.
    let mut nodes = Arc::new(BTreeMap::from([(pos(-17), 1), (pos(0), 2), (pos(5), 3)]));
    check(&mut pair, 100, &nodes, Some(0), [0, 40, 20]);
    check(&mut pair, 250, &nodes, None, [0, 40, 20]);
    // The legacy entry point may rebind a terminal between two shared calls.
    let mut alternate = (*nodes).clone();
    alternate.insert(pos(5), 1);
    for system in &mut pair {
        system.settle_circuit(300, &alternate, |plant| {
            plant.advance_to(300).unwrap();
            assert_eq!(plant.flows().link_used, [20, 40, 0]);
        });
    }
    check(&mut pair, 400, &nodes, None, [0, 40, 20]);
    let changed = Arc::make_mut(&mut nodes);
    changed.insert(pos(0), 3);
    changed.insert(pos(5), 2);
    check(&mut pair, 500, &nodes, None, [0, 20, 40]);
    for system in &mut pair {
        command(system, "remove_machine 5 210 -32");
        command(system, "place_machine 5 210 -32 1 1 100");
    }
    // Reuse the exact map. The replacement has ID 2, and after reload ID 1.
    check(&mut pair, 600, &nodes, Some(2), [0, 20, 40]);
    for system in &mut pair {
        *system = system.restore(system.version(), &system.save()).unwrap();
    }
    check(&mut pair, 750, &nodes, None, [0, 20, 40]);
}
