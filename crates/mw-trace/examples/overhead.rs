//! 每段打点花多少纳秒。
//! 运行：`cargo run --release -p mw-trace --features record --example overhead`

use std::hint::black_box;
use std::time::Instant;

const N: u64 = 2_000_000;

fn clock(_: u64) {
    black_box(Instant::now());
}

fn plain(i: u64) {
    black_box(i);
}

fn zoned(i: u64) {
    mw_trace::zone!("空段", i);
    black_box(i);
}

/// 取多轮里最快的一轮，受打扰最少。
fn per_call(f: fn(u64)) -> f64 {
    (0..15)
        .map(|_| {
            let t = Instant::now();
            (0..N).for_each(f);
            t.elapsed().as_nanos() as f64 / N as f64
        })
        .fold(f64::INFINITY, f64::min)
}

fn main() {
    let base = per_call(plain);
    println!("读一次时钟：{:.2} 纳秒", per_call(clock) - base);
    mw_trace::set_recording(false);
    println!("没打开：{:.2} 纳秒", per_call(zoned) - base);
    mw_trace::set_recording(true);
    println!("录制中：{:.2} 纳秒", per_call(zoned) - base);
    let c = mw_trace::capture();
    let records: usize = c.threads.iter().map(|t| t.records.len()).sum();
    println!(
        "每条记录存盘 {:.1} 字节",
        c.encode().len() as f64 / records.max(1) as f64
    );
}
