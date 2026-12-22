//! 工程单位测速。

use super::*;

/// 许多队一起施工时服务端每刻的耗时，以及下一条满额命令要多久。手动运行：
/// `cargo test --release -p mw-network --lib crew_stress -- --ignored --nocapture`。
#[test]
#[ignore = "测速用，结果取决于机器"]
fn crew_stress() {
    for crews in [1, 8, 32] {
        let dir = tempfile::tempdir().unwrap();
        let mut st = host(8);
        st.handoff = Some(HandoffLog::open(dir.path()).unwrap());
        // 创造模式不受仓容限制，能一直挖；日志和地形写入与生存一样。
        let all: Vec<ChunkPos> = st.wildlife.loaded.iter().copied().collect();
        let mut slowest_order = 0f64;
        for n in 1..=crews {
            let who = PlayerId(n);
            for &at in &all {
                let ticket = hash_ticket(&[n as u8; 32]);
                st.grants.grant(ticket, who, 1, at).unwrap();
            }
            st.admit_player(who, None, [2.5, 16.0, 3.5], 0);
            st.stand_for_test(who, [2.5, 16.0, 3.5]);
            creative(&mut st, who);
            let t = std::time::Instant::now();
            send(&mut st, who, 1, work([0, 0], [127, 127], Job::Dig(3))).unwrap();
            slowest_order = slowest_order.max(t.elapsed().as_secs_f64() * 1e3);
        }
        run(&mut st, 3);
        let mut times: Vec<f64> = (0..600)
            .map(|_| {
                let t = std::time::Instant::now();
                run(&mut st, 1);
                crate::authority::state::refresh_publications(&mut st).unwrap();
                t.elapsed().as_secs_f64() * 1e3
            })
            .collect();
        times.sort_by(f64::total_cmp);
        println!(
            "{crews} 队：每刻中位 {:.2} ms、P99 {:.2} ms、最长 {:.2} ms；下令最慢 {slowest_order:.1} ms",
            times[300], times[594], times[599]
        );
    }
}
