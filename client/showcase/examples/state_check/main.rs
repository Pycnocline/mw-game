//! 找分歧：同一份存档用两种推进方式各跑一遍，指出从哪一刻、哪个系统开始不一样。
//! 工业约定是“相同输入在不同更新频率和线程数下结果一致”，这里拿真实存档核对它。
//!
//! cargo run --release --locked -p mw-showcase --example state_check -- --world 存档目录 \
//!     --seconds 60 --a 20x1 --b 60x4 --out 结果.mwstates
//! 推进方式写成“每秒帧数x工业线程数”。存档会先复制一份，原档不动。
//! 返回码：0 一致，1 出错，3 不一致。

mod run;

use mw_trace_model::states::{Part, Report};
use run::{Options, Pace, Window};
use std::process::ExitCode;

/// 先粗查一遍，再在出问题的那一段里细查。
const COARSE_MS: u64 = 1000;
const FINE_MS: u64 = 50;

fn check(o: &Options) -> Result<bool, String> {
    let part = |from, to, every| -> Result<Part, String> {
        let window = Window { from, to, every };
        Ok(Part::new(
            &run::track(o, o.a, window)?,
            &run::track(o, o.b, window)?,
        ))
    };
    let mut parts = vec![part(0, o.seconds * 1000, COARSE_MS)?];
    let coarse = parts[0].first().map(|(at, _)| at);
    if let Some(at) = coarse {
        parts.push(part(at.saturating_sub(COARSE_MS), at, FINE_MS)?);
    }
    let name = o.world.canonicalize().unwrap_or(o.world.clone());
    let report = Report {
        world: name
            .file_name()
            .map_or(String::new(), |n| n.to_string_lossy().into()),
        runs: [o.a.to_string(), o.b.to_string()],
        parts,
    };
    print(&report, o.seconds);
    if let Some(path) = &o.out {
        std::fs::write(path, report.encode())
            .map_err(|e| format!("写不了 {}：{e}", path.display()))?;
        println!("结果存到 {}，用 mw-inspector 打开看", path.display());
    }
    Ok(coarse.is_none())
}

fn print(report: &Report, seconds: u64) {
    let whole = &report.parts[0];
    // 细查没有重现，说明同一种推进方式自己就不稳定，照实报告粗查的结果。
    let fine = report.parts.get(1).and_then(Part::first);
    let Some((at, rows)) = fine.or(whole.first()) else {
        println!("一致：{seconds} 秒，每 {COARSE_MS} 毫秒核对一次");
        let moved = whole.moved();
        println!(
            "{} 个系统，其中 {moved} 个在这段时间里有变化",
            whole.rows.len()
        );
        return;
    };
    if fine.is_none() {
        println!("细查没有重现，同一种推进方式每次跑的结果可能就不同。下面是粗查的结果。");
    }
    let [a, b] = &report.runs;
    println!("不一致：开跑后第 {at} 毫秒，{a} 与 {b} 第一次不同");
    let size = |s: Option<usize>| s.map_or("没有".to_owned(), |n| format!("{n} 字节"));
    for r in rows {
        if let Some(f) = r.first {
            let [x, y] = f.sizes.map(size);
            println!("  {}：{x} / {y}，从第 {} 字节起不同", r.name, f.offset);
        }
    }
}

fn main() -> ExitCode {
    let result = Options::parse(std::env::args().skip(1)).and_then(|o| check(&o));
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::from(3),
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}

impl std::fmt::Display for Pace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.fps, self.threads)
    }
}
