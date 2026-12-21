//! 共用吸物箱候选查询对照，仅计时调度和查询，不含动作、物理、日志与界面。
//! cargo test --release --locked -p mw-factory-host --test vacuum_search -- --ignored --nocapture
use mw_factory_host::{VacuumCandidate, VacuumSite};
use mw_logistics::logistics_misc_later::{VACUUM_INTERVAL_MS as PERIOD, VACUUM_RANGE as RANGE};
use std::time::Instant;

type Drop = (u64, [f32; 3]);

fn scan(cells: &[[i32; 3]], drops: &[Drop], now_ms: u64) -> Vec<VacuumCandidate> {
    let mut result = Vec::new();
    for &(drop_id, pos) in drops {
        let at = pos.map(|f| f.floor() as i64);
        for &chest in cells {
            if (0..3).all(|i| at[i].abs_diff(i64::from(chest[i])) <= RANGE as u64) {
                result.push(VacuumCandidate {
                    chest,
                    drop_id,
                    now_ms,
                    pulse: now_ms / PERIOD,
                    range: RANGE,
                    allow: None,
                });
            }
        }
    }
    result.sort_unstable_by_key(|c| (c.now_ms, c.chest, c.drop_id));
    result
}

fn bench(count: usize, stacks: usize, spacing: i32) {
    let mut site = VacuumSite::default();
    let cells: Vec<_> = (0..count as i32)
        .map(|i| [i % 64 * spacing - 500, 64, i / 64 * spacing - 500])
        .collect();
    for &p in &cells {
        assert!(site.place(p, 0));
    }
    let drops: Vec<_> = (0..stacks)
        .map(|i| {
            let [x, y, z] = cells[(i * 103) % count].map(|v| v as f32);
            (i as u64, [x + (i % 17) as f32, y + 0.5, z - 1.0])
        })
        .rev()
        .collect();
    let mut indexed = Vec::new();
    let mut direct = Vec::new();
    let mut hits = 0;
    for step in 1..=110 {
        let t = step * PERIOD;
        let mut gather = || {
            let start = Instant::now();
            let out = site.candidates(t, drops.iter().copied());
            let ns = start.elapsed().as_nanos();
            if step > 10 {
                indexed.push(ns);
            }
            out
        };
        let mut compare = || {
            let start = Instant::now();
            let out = scan(&cells, &drops, t);
            let ns = start.elapsed().as_nanos();
            if step > 10 {
                direct.push(ns);
            }
            out
        };
        let (a, b) = if step % 2 == 0 {
            (gather(), compare())
        } else {
            (compare(), gather())
        };
        assert_eq!(a, b);
        hits = a.len();
    }
    for (method, mut times) in [("scan", direct), ("index", indexed)] {
        times.sort_unstable();
        let mean = times.iter().sum::<u128>() as f64 / times.len() as f64;
        println!(
            "{count},{stacks},{spacing},{hits},{method},{mean:.2},{}",
            times[98]
        );
    }
}

#[test]
#[ignore = "性能对照，使用优化构建单独运行"]
fn vacuum_search() {
    println!("chests,stacks,spacing,hits,method,avg_ns,p99_ns");
    for n in [1, 8, 64, 512, 4096] {
        bench(n, 512, 24);
    }
    bench(512, 128, 2);
    bench(4096, 0, 24);
}
