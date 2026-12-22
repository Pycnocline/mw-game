//! 存档体检：哪部分占地方，最近一次保存写了多少、其中多少是白写的。只读，不改存档。
//!
//! cargo run --release --locked -p mw-save --example save_report -- 存档目录 [另一份存档]
//! 给两份时另列各部分的大小差。

use mw_save::inspect::{inspect, Report};
use std::path::Path;
use std::process::ExitCode;

/// 每张表最多列几行。
const ROWS: usize = 20;

fn kib(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / 1024.0)
}

fn sizes(r: &Report) {
    let t = r.total();
    println!(
        "第 {} 代：{} 个文件，{} KiB",
        r.generation,
        t.files,
        kib(t.bytes)
    );
    println!("另有清单 {} KiB，每次保存都重写", kib(r.manifest_bytes));
    println!("\n占地方最多的（KiB、文件数）");
    let mut rows: Vec<_> = r.parts.iter().collect();
    rows.sort_by_key(|(_, p)| std::cmp::Reverse(p.bytes));
    for (name, p) in rows.iter().take(ROWS) {
        println!("{:>10} {:>6}  {name}", kib(p.bytes), p.files);
    }
}

fn writes(r: &Report) {
    let Some(previous) = r.previous else {
        println!("\n上一代不在磁盘上，看不出最近一次保存写了多少。");
        return;
    };
    let t = r.total();
    println!(
        "\n最近一次保存（对照第 {previous} 代）：重写 {} 个文件、{} KiB，其中内容变了的 {} KiB",
        t.written_files,
        kib(t.written),
        kib(t.changed)
    );
    println!("白写最多的（重写、变了、文件数）");
    let mut rows: Vec<_> = r.parts.iter().filter(|(_, p)| p.written > 0).collect();
    rows.sort_by_key(|(_, p)| std::cmp::Reverse((p.written - p.changed, p.written)));
    for (name, p) in rows.iter().take(ROWS) {
        let (w, c) = (kib(p.written), kib(p.changed));
        println!("{w:>10} {c:>10} {:>6}  {name}", p.written_files);
    }
}

fn compare(new: &Report, old: &Report) {
    println!("\n和另一份存档比，大小变了的（之前、现在，KiB）");
    let mut names: Vec<&String> = new.parts.keys().chain(old.parts.keys()).collect();
    names.sort();
    names.dedup();
    let size = |r: &Report, n: &str| r.parts.get(n).map_or(0, |p| p.bytes);
    let mut rows: Vec<_> = names
        .into_iter()
        .map(|n| (n, size(old, n), size(new, n)))
        .filter(|(_, a, b)| a != b)
        .collect();
    rows.sort_by_key(|(_, a, b)| std::cmp::Reverse(a.abs_diff(*b)));
    for (name, a, b) in rows.iter().take(ROWS) {
        println!("{:>10} {:>10}  {name}", kib(*a), kib(*b));
    }
}

fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let world = args
        .next()
        .ok_or("用法：save_report 存档目录 [另一份存档]")?;
    let report = inspect(Path::new(&world)).map_err(|e| e.to_string())?;
    sizes(&report);
    writes(&report);
    if let Some(other) = args.next() {
        compare(
            &report,
            &inspect(Path::new(&other)).map_err(|e| e.to_string())?,
        );
    }
    Ok(())
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
