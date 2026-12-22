//! 启动规模压测：按现有内容量的倍数合成假内容，逐段量进世界前后的开销。
//!
//! `cargo run --release -p mw-desktop --example startup_scale -- 倍数`，一次只跑一档，峰值内存才可比。
//! 假内容只在内存和 `target/startup-scale/` 里，不进正式内容包。
//! 说明见 `docs/guides/startup-scale.md`。

mod meter;
mod stages;
mod synth;

#[global_allocator]
static ALLOC: meter::Counting = meter::Counting;

fn main() -> Result<(), String> {
    let mult: usize = std::env::args()
        .nth(1)
        .and_then(|v| v.parse().ok())
        .filter(|&m| m >= 1)
        .ok_or("用法：startup_scale 倍数（1、10、50……）")?;
    stages::run(mult)
}
