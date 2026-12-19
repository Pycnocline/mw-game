//! 桌面配电由贪心切到最大流前后的对照：并联、对向、环网三类拓扑，
//! 以及拥塞网状图的耗时回归检查。期望值均按拓扑手工推导，不取自被测实现。
#[allow(dead_code)]
mod common;
use common::*;
use mw_power::*;
use std::time::Instant;

fn fed(mut grid: Grid, outputs: &[Power]) -> Grid {
    for (i, p) in outputs.iter().enumerate() {
        grid.set_free_output(i, *p);
    }
    grid
}

/// 并联：两根容量 30 的线并排，电源 60，负载 40。单路径贪心塞不下，最大流 30 + 10 分两路。
#[test]
fn parallel_cables_split_one_batch() {
    let grid = fed(
        Grid::new(GridSpec {
            nodes: 2,
            links: vec![cable(0, 1, 1, 30), cable(0, 1, 1, 30)],
            sources: vec![free(0, 1, 2, 0, 1, 60)],
            ..Default::default()
        }),
        &[60],
    );
    let loads = [load(0, 1, 1, 2, 40)];
    let old = grid.allocate(&GreedyAllocator, &loads);
    assert_eq!((granted(&old), old.link_used), (vec![0], vec![0, 0]));
    let new = grid.dispatch(&loads);
    assert_eq!((granted(&new), new.link_used), (vec![40], vec![30, 10]));
    assert_eq!(new.source_out, [40]);
}

/// 对向：一根容量 4 的线两端各有电源 4 与 6，先排队的远端负载占满线后，近端负载断供。
/// 最大流把线上流量反向抵消，两台都运行，线只承载 2。
#[test]
fn opposing_demands_cancel_on_the_shared_cable() {
    let grid = fed(
        Grid::new(GridSpec {
            nodes: 2,
            links: vec![cable(0, 1, 1, 4)],
            sources: vec![free(0, 1, 1, 0, 1, 4), free(1, 1, 1, 1, 2, 6)],
            ..Default::default()
        }),
        &[4, 6],
    );
    let loads = [load(2, 1, 1, 1, 4), load(1, 0, 1, 1, 6)];
    assert_eq!(granted(&grid.allocate(&GreedyAllocator, &loads)), [4, 0]);
    let new = grid.dispatch(&loads);
    assert_eq!(granted(&new), [4, 6]);
    assert_eq!(
        (new.source_out.clone(), new.link_used.clone()),
        (vec![4, 6], vec![2])
    );
}

/// 环网：4 点环每边容量 10，电源 20 在 0，负载 20 在对角 2。贪心只走一侧，最大流两侧各 10。
#[test]
fn ring_uses_both_sides() {
    let grid = fed(
        Grid::new(GridSpec {
            nodes: 4,
            links: vec![
                cable(0, 1, 1, 10),
                cable(1, 2, 1, 10),
                cable(2, 3, 1, 10),
                cable(3, 0, 1, 10),
            ],
            sources: vec![free(0, 1, 2, 0, 1, 20)],
            ..Default::default()
        }),
        &[20],
    );
    let loads = [load(0, 2, 1, 2, 20)];
    assert_eq!(granted(&grid.allocate(&GreedyAllocator, &loads)), [0]);
    let new = grid.dispatch(&loads);
    assert_eq!((granted(&new), new.link_used), (vec![20], vec![10; 4]));
}

/// 桌面规模的拥塞网状图：N×N 方格、每边容量只够一台负载、少量电源集中在一角。
/// 失败负载占多数，最坏情形下最大流会反复搜索，这里卡住耗时上限防止回归。
/// 同时核对授电总量不超过电源出力、线缆占用不超过容量。
#[test]
fn congested_mesh_stays_within_time_budget() {
    const N: usize = 24;
    let id = |x: usize, y: usize| y * N + x;
    let mut links = Vec::new();
    for y in 0..N {
        for x in 0..N {
            if x + 1 < N {
                links.push(cable(id(x, y), id(x + 1, y), 1, 10));
            }
            if y + 1 < N {
                links.push(cable(id(x, y), id(x, y + 1), 1, 10));
            }
        }
    }
    let sources: Vec<Source> = (0..4)
        .map(|i| free(id(i, 0), 1, 4, i as u32, 1, 100))
        .collect();
    let grid = fed(
        Grid::new(GridSpec {
            nodes: N * N,
            links,
            sources,
            ..Default::default()
        }),
        &[100; 4],
    );
    let loads: Vec<LoadReq> = (0..N * N / 2)
        .map(|i| load(i, id((i * 7) % N, N - 1 - (i * 3) % (N / 2)), 1, 1, 10))
        .collect();
    let t = Instant::now();
    let a = grid.dispatch(&loads);
    let flow = t.elapsed();
    let t = Instant::now();
    let _ = grid.allocate(&GreedyAllocator, &loads);
    let greedy = t.elapsed();
    println!("congested mesh: flow {flow:?}, greedy {greedy:?}");
    assert!(a.source_out.iter().sum::<Power>() <= 400);
    assert_eq!(
        granted(&a).iter().sum::<Power>(),
        a.source_out.iter().sum::<Power>()
    );
    assert!(a.link_used.iter().all(|&u| u <= 10));
    // 只拦量级回归：不超过贪心的 10 倍，或不超过 1 秒（取较宽者），与机器快慢无关。
    let limit = (greedy * 10).max(std::time::Duration::from_secs(1));
    assert!(
        flow < limit,
        "flow dispatch too slow: {flow:?} vs greedy {greedy:?}"
    );
}
