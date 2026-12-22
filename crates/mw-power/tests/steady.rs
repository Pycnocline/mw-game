//! 名单按申请先后定，走线按固定次序定：名单与完整求解逐项相同，走线与先后和历史无关。
#[allow(dead_code)]
mod common;
use common::forests::*;
use common::*;
use mw_power::*;

fn shuffle(rng: &mut Rng, loads: &mut [LoadReq]) {
    for i in (1..loads.len()).rev() {
        loads.swap(i, rng.pick(i + 1));
    }
    for (id, load) in loads.iter_mut().enumerate() {
        load.id = id;
    }
}

fn granted(a: &Allocation) -> Vec<Power> {
    a.loads.iter().map(|r| r.granted).collect()
}

/// 停电原因应是名单上的都供上之后再来申请时的原因。
fn check_reasons(grid: &Grid, loads: &[LoadReq], full: &Allocation, result: &Allocation) {
    let on = |i: &usize| full.loads[*i].wait == Wait::None;
    let served: Vec<_> = (0..loads.len()).filter(on).map(|i| loads[i]).collect();
    let short = |w: Wait| !matches!(w, Wait::None | Wait::Status(_) | Wait::PortLimit);
    for (i, r) in result.loads.iter().enumerate() {
        let expected = full.loads[i];
        if !short(expected.wait) {
            assert_eq!(*r, expected);
            continue;
        }
        let mut asked = served.clone();
        let mut port = loads[i].port;
        port.seq = u32::MAX;
        asked.push(LoadReq { port, ..loads[i] });
        (0..).zip(&mut asked).for_each(|(id, load)| load.id = id);
        assert_eq!(r.wait, grid.dispatch(&asked).loads.last().unwrap().wait);
    }
}

#[test]
fn the_same_machines_get_power_and_the_routes_forget_the_order() {
    let (mut short, mut full, mut moved) = (0, 0, 0);
    for seed in 1..=300 {
        let mut rng = Rng(0xd1b5_4a32_d192_ed03u64.wrapping_mul(seed));
        let mut grid = forest(&mut rng);
        let nodes = grid.spec().nodes;
        let mut kept = SteadyFlow::default();
        let mut loads: Vec<LoadReq> = Vec::new();
        let mut seq = 100;
        for round in 0..8 {
            if rng.below(2) == 0 {
                refill(&mut rng, &mut grid);
            }
            // 半数场景申请很少，多半人人有电。
            for _ in 0..rng.pick(if seed % 2 == 0 { 25 } else { 3 }) {
                // 有时在同一处再要一份多少不同的，两份供不上的原因可能不同。
                let node = match loads.last() {
                    Some(last) if rng.below(4) == 0 => last.port.node,
                    _ => rng.pick(nodes),
                };
                let mut req = load(0, node, 0, 4, rng.below(if seed % 2 == 0 { 20 } else { 6 }));
                seq += 1;
                req.port.seq = seq;
                loads.push(req);
                // 同一台设备的第二批，与第一批除编号外完全相同。
                if rng.below(4) == 0 {
                    loads.push(req);
                }
            }
            for _ in 0..3 {
                shuffle(&mut rng, &mut loads);
                let expected = grid.dispatch(&loads);
                let result = kept.allocate(&grid, &FlowAllocator, &loads, &Serial);
                assert_eq!(granted(&result), granted(&expected), "{seed} {round}");
                if round % 4 == 0 {
                    check_reasons(&grid, &loads, &expected, &result);
                }
                let fresh = SteadyFlow::default().allocate(&grid, &FlowAllocator, &loads, &Serial);
                assert_eq!(result, fresh, "{seed} {round}");
                let lost = |r: &LoadResult| !matches!(r.wait, Wait::None | Wait::Status(_));
                if expected.loads.iter().any(lost) {
                    short += 1;
                } else {
                    full += 1;
                }
                // 名单相同，各电源出多少、每条电缆走多少也就定了，只有停电原因可能换说法。
                let flows = |a: Allocation| (a.source_out, a.store_out, a.store_in, a.link_used);
                moved += usize::from(result.loads != expected.loads);
                assert_eq!(flows(result), flows(expected), "{seed} {round}");
            }
        }
    }
    assert!(short > 500, "要有不够分的：{short}");
    assert!(full > 500, "要有够分的：{full}");
    println!("停电原因不同：{moved}");
}

#[test]
fn a_change_in_supply_is_never_missed() {
    let mut rng = Rng(77);
    let mut grid = forest(&mut rng);
    refill(&mut rng, &mut grid);
    let nodes = grid.spec().nodes;
    let mut loads: Vec<_> = (0..40).map(|i| load(i, rng.pick(nodes), 0, 4, 5)).collect();
    let mut kept = SteadyFlow::default();
    for _ in 0..200 {
        let source = rng.pick(grid.spec().sources.len());
        match grid.spec().sources[source].kind {
            SourceKind::Free => grid.set_free_output(source, rng.below(9)),
            SourceKind::Fuel if rng.below(2) == 0 => drop(grid.take_fuel(source)),
            SourceKind::Fuel => grid.add_fuel(source, rng.below(9)),
        }
        if rng.below(5) == 0 && !grid.spec().stores.is_empty() {
            let store = rng.pick(grid.spec().stores.len());
            grid.set_stored(store, rng.below(3) * 5);
        }
        shuffle(&mut rng, &mut loads);
        let result = kept.allocate(&grid, &FlowAllocator, &loads, &Serial);
        let fresh = SteadyFlow::default().allocate(&grid, &FlowAllocator, &loads, &Serial);
        assert_eq!(result, fresh);
        assert_eq!(granted(&result), granted(&grid.dispatch(&loads)));
    }
}
