use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_machine::{Inventory as Stock, Machine, Mode, Plant, Recipe};
use mw_machine_ui::{MachineAdapter, IN_SLOTS};
use mw_power::{GreedyAllocator, Grid, GridSpec, Port, Source, SourceKind};
use mw_sandbox::builtin;
use mw_ui::machine::MachineModel;

fn id(reg: &ItemRegistry, key: &str) -> u32 {
    reg.id(key).unwrap().0
}

fn stack(reg: &ItemRegistry, key: &str, n: u32) -> ItemStack {
    ItemStack::new(reg.id(key).unwrap(), n)
}

fn machine(out_cap: u32) -> Machine {
    let port = Port {
        node: 0,
        tier: 0,
        width: 4,
        seq: 1,
    };
    Machine::new(3, 2, port, Stock::new(1000), Stock::new(out_cap))
}

fn plant(machine: Machine) -> Plant {
    let mut spec = GridSpec {
        nodes: 1,
        ..Default::default()
    };
    let port = Port {
        node: 0,
        tier: 3,
        width: 4,
        seq: 0,
    };
    spec.sources.push(Source {
        port,
        kind: SourceKind::Free,
        priority: 1,
        max_output: 100,
    });
    let mut grid = Grid::new(spec);
    grid.set_free_output(0, 100);
    let mut p = Plant::new(grid, Box::new(GreedyAllocator));
    p.add_machine(machine);
    p
}

#[test]
fn stock_is_laid_out_in_slots_and_player_changes_are_written_back() {
    let (reg, _) = builtin().unwrap();
    let mut m = machine(1000);
    m.input.insert(id(&reg, "copper_ore"), 70);
    m.output.insert(id(&reg, "copper_ingot"), 5);
    let mut a = MachineAdapter::new(&mut m, &reg, "熔炉");
    assert_eq!(a.inv().get(0), Some(stack(&reg, "copper_ore", 64)));
    assert_eq!(a.inv().get(1), Some(stack(&reg, "copper_ore", 6)));
    assert_eq!(a.inv().get(IN_SLOTS), Some(stack(&reg, "copper_ingot", 5)));
    assert!(a.accepts(0, ItemId(id(&reg, "coal"))));
    assert!(
        !a.accepts(IN_SLOTS, ItemId(id(&reg, "coal"))),
        "输出格不接受放入"
    );
    a.inv_mut().take_from(1, 6);
    a.inv_mut().set(2, Some(stack(&reg, "coal", 10)));
    a.inv_mut().take_from(IN_SLOTS, 3);
    assert!(a.finish().is_empty());
    assert_eq!(m.input.count(id(&reg, "copper_ore")), 64);
    assert_eq!(m.input.count(id(&reg, "coal")), 10);
    assert_eq!(m.output.count(id(&reg, "copper_ingot")), 2);
}

#[test]
fn what_the_machine_cannot_hold_is_refunded() {
    let (reg, _) = builtin().unwrap();
    let mut m = machine(1000);
    m.input.set_capacity(id(&reg, "coal"), 4);
    let mut a = MachineAdapter::new(&mut m, &reg, "熔炉");
    assert!(a.accepts(0, ItemId(id(&reg, "coal"))));
    a.inv_mut().set(0, Some(stack(&reg, "coal", 10)));
    assert_eq!(a.finish(), vec![stack(&reg, "coal", 6)]);
    assert_eq!(m.input.count(id(&reg, "coal")), 4);
}

#[test]
fn stock_that_does_not_fit_the_slots_is_never_taken_by_mistake() {
    let (reg, _) = builtin().unwrap();
    let mut m = machine(1000);
    for key in ["log", "plank", "stone", "sand", "coal", "gear"] {
        m.input.insert(id(&reg, key), 64);
    }
    let mut a = MachineAdapter::new(&mut m, &reg, "熔炉");
    let shown: u32 = (0..IN_SLOTS)
        .filter_map(|i| a.inv().get(i))
        .map(|s| s.count)
        .sum();
    assert_eq!(shown, 64 * IN_SLOTS as u32);
    for i in 0..IN_SLOTS {
        a.inv_mut().take_from(i, 64);
    }
    assert!(a.finish().is_empty());
    let left: u32 = ["log", "plank", "stone", "sand", "coal", "gear"]
        .iter()
        .map(|k| m.input.count(id(&reg, k)))
        .sum();
    assert_eq!(
        left,
        64 * 6 - 64 * IN_SLOTS as u32,
        "没显示出来的库存原样保留"
    );
}

#[test]
fn progress_gauge_follows_the_running_batch() {
    let (reg, _) = builtin().unwrap();
    let (ore, ingot) = (id(&reg, "copper_ore"), id(&reg, "copper_ingot"));
    let mut m = machine(1000);
    m.input.insert(ore, 10);
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ore, 1)],
        outputs: vec![(ingot, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 4000,
            power: 10,
        }],
    };
    m.set_order(recipe, 1, 0).unwrap();
    let mut p = plant(m);
    {
        let mut m = p.machine_mut(0);
        let a = MachineAdapter::new(&mut m, &reg, "熔炉");
        assert_eq!(a.gauge(0), (0, 1), "还没有批次时进度为空");
    }
    p.advance_to(1000).unwrap();
    let mut m = p.machine_mut(0);
    let a = MachineAdapter::new(&mut m, &reg, "熔炉");
    let (done, total) = a.gauge(0);
    assert!(total == 4000 && done > 0 && done < total, "{done}/{total}");
}

#[test]
fn power_gauge_is_full_while_running_and_empty_when_idle() {
    let (reg, _) = builtin().unwrap();
    let (ore, ingot) = (id(&reg, "copper_ore"), id(&reg, "copper_ingot"));
    let mut m = machine(1000);
    m.input.insert(ore, 10);
    let recipe = Recipe {
        id: 1,
        min_tier: 0,
        inputs: vec![(ore, 1)],
        outputs: vec![(ingot, 1)],
        fluids: Default::default(),
        modes: vec![Mode {
            duration_ms: 4000,
            power: 10,
        }],
    };
    m.set_order(recipe, 1, 0).unwrap();
    let mut p = plant(m);
    {
        let mut m = p.machine_mut(0);
        let a = MachineAdapter::new(&mut m, &reg, "熔炉");
        assert_eq!(a.gauge(1), (0, 1), "没有批次时供电表为空");
    }
    p.advance_to(1000).unwrap();
    let mut m = p.machine_mut(0);
    let a = MachineAdapter::new(&mut m, &reg, "熔炉");
    assert_eq!(a.gauge(1), (10, 10), "批次在跑，需求全部满足");
}
