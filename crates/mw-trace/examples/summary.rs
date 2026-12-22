//! 把录制文件里各泳道的耗时合计印出来。
//! 运行：`cargo run --release -p mw-trace --example summary 文件`

use mw_trace::{Capture, Kind};
use std::collections::BTreeMap;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let path = std::env::args_os().nth(1).ok_or("需要录制文件")?;
    let c = Capture::decode(&std::fs::read(path)?)?;
    for (k, v) in &c.meta {
        println!("{k}：{v}");
    }
    for t in &c.threads {
        println!("\n{}（{} 条）", t.name, t.records.len());
        let mut sums: BTreeMap<u32, (u64, u64, u64)> = BTreeMap::new();
        for r in t.records.iter().filter(|r| r.kind != Kind::Plot) {
            let ns = r.end - r.start;
            let s = sums.entry(r.site).or_default();
            *s = (s.0 + 1, s.1 + ns, s.2.max(ns));
        }
        let mut rows: Vec<_> = sums.into_iter().collect();
        rows.sort_by_key(|(_, s)| std::cmp::Reverse(s.1));
        for (site, (count, sum, max)) in rows {
            let ms = |ns: u64| ns as f64 / 1e6;
            let name = &c.sites[site as usize].name;
            println!(
                "  {:>9.2} 毫秒  {count:>6} 次  最长 {:>8.3}  {name}",
                ms(sum),
                ms(max)
            );
        }
    }
    Ok(())
}
