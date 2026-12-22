//! 服务端爆炸测速。

use super::*;

/// 几万个炸药一起炸时服务端每刻的耗时。手动运行：
/// `cargo test --release -p mw-network --lib blast_stress -- --ignored --nocapture`。
#[test]
#[ignore = "测速用，结果取决于机器"]
fn blast_stress() {
    // 48×22×48 共 50688 个炸药堆在 8×8×8 个区块的石头正中，全部同时起爆。
    let heap: Vec<_> = (0..48 * 22 * 48)
        .map(|i| [40 + i % 48, 50 + i / 48 / 48, 40 + i / 48 % 48])
        .collect();
    stress("堆在一起", &heap, false);
    // 信号点燃要逐个核对登记玩家，拿 150 个来量。
    stress("150 人的服，信号点燃", &heap, true);
    // 每隔两格一个，铺满 110×110×41，共 12936 个，各炸各的坑。
    let field: Vec<_> = (0..42 * 28 * 11)
        .map(|i| [3 + i % 42 * 3 % 124, 40 + i / 1176 * 4, 3 + i / 42 % 28 * 4])
        .collect();
    stress("散开铺满", &field, false);
}

fn stress(title: &str, sites: &[[i32; 3]], signal: bool) {
    let put: Vec<_> = sites.iter().map(|&p| (p, CHARGE)).collect();
    let dir = tempfile::tempdir().unwrap();
    let mut st = host(8, &put);
    st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
    // 开服头一刻各系统要把现有区块过一遍，不算在爆炸头上。
    run(&mut st, 3);
    let lit = if signal {
        let all: Vec<_> = terrain(&st).chunks.keys().copied().collect();
        for n in 3..=150 {
            for &at in &all {
                let ticket = hash_ticket(&[n; 32]);
                st.grants.grant(ticket, PlayerId(n.into()), 1, at).unwrap();
            }
        }
        st.grants.set_blast_access(BlastAccess::Everyone);
        st.ignite_by_signal(sites, 50).unwrap()
    } else {
        st.ignite_charges(P, sites, 50).unwrap()
    };
    assert_eq!(lit, sites.len());
    let mut times = Vec::new();
    while times.len() < 2000 && !(st.blast_idle() && times.len() > 1) {
        let t = std::time::Instant::now();
        run(&mut st, 1);
        crate::authority::state::refresh_publications(&mut st).unwrap();
        times.push(t.elapsed().as_secs_f64() * 1e3);
    }
    let ticks = times.len();
    let slowest = (0..ticks).max_by(|&a, &b| times[a].total_cmp(&times[b]));
    times.sort_by(f64::total_cmp);
    let chunks = terrain(&st).chunks.keys();
    let dug: usize = chunks.map(|&c| holes(&st, c)).sum();
    println!(
        "{title}，{} 个炸药：{ticks} 刻炸完，每刻中位 {:.1} ms、P99 {:.1} ms、最长 {:.1} ms，清掉 {dug} 格；最慢的是第 {} 刻",
        sites.len(),
        times[ticks / 2],
        times[ticks * 99 / 100],
        times[ticks - 1],
        slowest.unwrap_or(0) + 1
    );
}
