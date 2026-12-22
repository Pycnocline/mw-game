//! 分电结果只看电网现在的样子：改过线、拆过东西、重开过存档，都与从没发生过一样。
#[allow(dead_code)]
mod common;
use common::forests::*;
use common::*;
use mw_power::*;

fn solve(plan: &mut SteadyFlow, grid: &Grid, loads: &[LoadReq]) -> Allocation {
    plan.allocate(grid, &FlowAllocator, loads, &Serial)
}

/// 沿用旧对象与新建对象相同，流量和名单与完整求解相同。
fn check(kept: &mut SteadyFlow, grid: &Grid, loads: &[LoadReq]) -> Allocation {
    let result = solve(kept, grid, loads);
    assert_eq!(result, solve(&mut SteadyFlow::default(), grid, loads));
    let full = grid.dispatch(loads);
    assert_eq!(granted(&result), granted(&full));
    let flows = |a: &Allocation| {
        let a = a.clone();
        (a.source_out, a.store_out, a.store_in, a.link_used)
    };
    assert_eq!(flows(&result), flows(&full));
    for (mine, full) in result.loads.iter().zip(&full.loads) {
        // 端口额度和电压的问题不归走线管，两边说法必须一致。
        let own = |w| matches!(w, Wait::PortLimit | Wait::Status(_));
        assert!(mine.wait == full.wait || !own(mine.wait) && !own(full.wait));
    }
    result
}

/// 重开存档：拆掉的电源和储能连编号一起消失。电源都开满。
fn reopen(grid: &Grid) -> Grid {
    let mut spec = grid.spec().clone();
    spec.sources.retain(|s| s.port.node != usize::MAX);
    spec.stores.retain(|s| s.port.node != usize::MAX);
    let mut next = Grid::new(spec);
    let old = grid.spec();
    let live = (0..old.sources.len()).filter(|&i| old.sources[i].port.node != usize::MAX);
    for (new, i) in live.enumerate() {
        next.set_free_output(new, old.sources[i].max_output);
    }
    next
}

/// 一棵有分岔的树加若干各自独立的电源，全部是风光一类。
fn site(rng: &mut Rng, tree: usize, sources: usize, lone: usize) -> Grid {
    let links = (1..tree)
        .map(|b| cable(rng.pick(b), b, 0, 5 + rng.below(30)))
        .collect();
    let on_tree = (0..sources).map(|i| free(rng.pick(tree), 0, 4, i as u32, 1, 3 + rng.below(6)));
    let mut list: Vec<_> = on_tree.collect();
    list.extend((0..lone).map(|i| free(tree + i, 0, 4, 1000 + i as u32, 0, 10)));
    let mut grid = Grid::new(GridSpec {
        nodes: tree + lone,
        links,
        sources: list,
        stores: vec![],
    });
    for i in 0..sources + lone {
        grid.set_free_output(i, grid.spec().sources[i].max_output);
    }
    grid
}

fn requests(rng: &mut Rng, tree: usize) -> Vec<LoadReq> {
    (0..80)
        .map(|i| load(i, rng.pick(tree), 0, 4, 2 + rng.below(20)))
        .collect()
}

#[test]
fn removed_machines_leave_no_trace_after_a_reload() {
    for seed in 1..60 {
        // 分别卡在两条门槛上：孤立电源多得能另走捷径，和电源刚好不够多。
        for (sources, lone, removed) in [(70, 140, 50), (60, 0, 10), (70, 0, 3)] {
            let mut rng = Rng(seed * 0x9e37_79b9);
            let mut grid = site(&mut rng, 120, sources, lone);
            for i in 0..removed {
                let id = grid.add_source(free(0, 0, 4, 5000 + i, 1, 10));
                grid.retire_source(id);
            }
            let battery = grid.add_store(store(3, 0, 4, 50, 0, ChargeMode::Any));
            grid.add_store_port(battery, port(7, 0, 4, 6000));
            grid.retire_store(battery);
            let loads = requests(&mut rng, 120);
            let mut kept = SteadyFlow::default();
            let running = check(&mut kept, &grid, &loads);
            let opened = check(&mut SteadyFlow::default(), &reopen(&grid), &loads);
            assert_eq!(running.loads, opened.loads, "{seed} {sources} {lone}");
        }
    }
}

#[test]
fn rewiring_and_battery_room_are_never_missed() {
    let mut rng = Rng(9);
    for round in 0..12 {
        let mut grid = site(&mut rng, 120, 70, 0);
        // 存量够放满功率，也离装满很远，直到下面把它装到只差一点。
        let battery = grid.add_store(store(5, 0, 4, 1, 0, ChargeMode::Any));
        let loads: Vec<_> = requests(&mut rng, 120).into_iter().take(12).collect();
        let mut kept = SteadyFlow::default();
        // 拆掉多端口储能之后，同一个对象要换一条规则。
        let extra = (round % 2 == 0).then(|| {
            let extra = grid.add_store(store(8, 0, 4, 50, 0, ChargeMode::Any));
            grid.add_store_port(extra, port(9, 0, 4, 8000));
            extra
        });
        let short = requests(&mut rng, 120);
        check(&mut kept, &grid, &short);
        if let Some(extra) = extra {
            grid.retire_store(extra);
            check(&mut kept, &grid, &short);
        }
        for step in 0..40 {
            if step % 2 == 0 {
                grid.set_stored(battery, [500, 998, 999, 1000][rng.pick(4)]);
            } else {
                let at = rng.pick(grid.spec().links.len());
                let old = grid.remove_cable(at).unwrap();
                check(&mut kept, &grid, &loads);
                let new = Link {
                    capacity: 5 + rng.below(30),
                    ..old
                };
                grid.insert_cable(at, new).unwrap();
            }
            check(&mut kept, &grid, &loads);
        }
        // 反过来，中途多出一台多端口储能，也要马上换规则。
        let extra = grid.add_store(store(8, 0, 4, 1, 0, ChargeMode::Any));
        for at in [40, 80, 119] {
            grid.add_store_port(extra, port(at, 0, 4, 8000));
        }
        grid.set_stored(extra, 20);
        check(&mut kept, &grid, &short);
    }
}

#[test]
fn batteries_with_several_ports_share_one_limit() {
    let mut rng = Rng(31);
    for _ in 0..40 {
        let mut grid = site(&mut rng, 120, 70, 0);
        for i in 0..70 {
            grid.set_free_output(i, rng.below(2));
        }
        let battery = grid.add_store(store(rng.pick(120), 0, 4, 60, 0, ChargeMode::Any));
        for seq in 0..3 {
            grid.add_store_port(battery, port(rng.pick(120), 0, 4, 7000 + seq));
        }
        grid.set_stored(battery, 1 + rng.below(40));
        let loads = requests(&mut rng, 120);
        check(&mut SteadyFlow::default(), &grid, &loads);
    }
}

#[test]
fn one_port_asking_twice_spends_one_budget() {
    let mut limited = 0;
    for seed in 1..400 {
        let mut rng = Rng(seed * 0x1234_5677);
        let mut grid = site(&mut rng, 40, 70, 0);
        // 多数电源停着，端口额度和电源都会不够。
        (0..70).for_each(|i| grid.set_free_output(i, if rng.below(4) == 0 { 5 } else { 0 }));
        let mut loads: Vec<_> = (0..30)
            .map(|i| {
                let width = [1, 4][rng.pick(2)];
                let mut req = load(i, rng.pick(6), 0, width, 1 + rng.below(24));
                req.port.seq = 500 + rng.below(2) as u32;
                req
            })
            .collect();
        let mut kept = SteadyFlow::default();
        for _ in 0..12 {
            let (a, b) = (rng.pick(30), rng.pick(30));
            loads.swap(a, b);
            (0..).zip(&mut loads).for_each(|(id, load)| load.id = id);
            let result = check(&mut kept, &grid, &loads);
            limited += usize::from(result.loads.iter().any(|r| r.wait == Wait::PortLimit));
        }
    }
    assert!(limited > 100, "要有额度用完的：{limited}");
}

/// 一条直线和特别深的树缺电时仍按申请先后报原因，与完整求解逐字相同。
#[test]
fn straight_lines_and_deep_trees_keep_the_full_answer_when_short() {
    for (nodes, branch) in [(200, false), (1500, true)] {
        let mut links: Vec<_> = (1..nodes).map(|b| cable(b - 1, b, 0, 12)).collect();
        links.extend(branch.then(|| cable(3, nodes, 0, 12)));
        let mut rng = Rng(5);
        let sources = (0..80).map(|i| free(rng.pick(nodes), 0, 4, i, 0, 4));
        let mut grid = Grid::new(GridSpec {
            nodes: nodes + usize::from(branch),
            links,
            sources: sources.collect(),
            stores: vec![],
        });
        (0..80).for_each(|i| grid.set_free_output(i, 4));
        let mut kept = SteadyFlow::default();
        for _ in 0..5 {
            let loads: Vec<_> = (0..120)
                .map(|i| load(i, rng.pick(nodes), 0, 4, 1 + rng.below(9)))
                .collect();
            assert_eq!(solve(&mut kept, &grid, &loads), grid.dispatch(&loads));
        }
        let few: Vec<_> = (0..5).map(|i| load(i, 10 * i, 0, 4, 1)).collect();
        check(&mut kept, &grid, &few);
    }
}
