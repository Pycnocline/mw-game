//! 命令行入口：`mw-autoplay [--seed N] [--out 报告.md] [--until 里程碑] [--need 里程碑] [--plan 物品] [--save 目录] [--loud]`。
//!
//! `--save` 把存档留在这个新目录里，另写一份 `places.txt` 记下摆了哪些设备，给截图自查用。
//! `--need` 指定的里程碑没做到就以失败退出，给每晚自动跑用。

use mw_autoplay::bot::Bot;
use mw_autoplay::goals::GOALS;
use mw_stream::StreamConfig;
use std::time::Instant;

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let kept = args.iter().position(|a| a == "--save");
    let kept = kept.map(|i| args.get(i + 1).ok_or("--save 需要目录"));
    if let Some(dir) = kept.transpose()? {
        let dir = std::path::Path::new(dir);
        if dir.exists() {
            return Err(format!("存档目录已存在：{}", dir.display()));
        }
        return play(dir, &args);
    }
    let dir = std::env::temp_dir().join(format!("mw-autoplay-{}", std::process::id()));
    if dir.exists() {
        return Err(format!("临时存档目录已存在：{}", dir.display()));
    }
    let out = play(&dir, &args);
    let _ = std::fs::remove_dir_all(&dir);
    out
}

fn play(dir: &std::path::Path, args: &[String]) -> Result<(), String> {
    let value = |name: &str| {
        let at = args.iter().position(|a| a == name)?;
        args.get(at + 1).cloned()
    };
    let seed: i64 = value("--seed")
        .map_or(Ok(2026), |s| s.parse())
        .map_err(|_| "种子要是整数")?;
    let cfg = StreamConfig {
        radius_h: 5,
        radius_v: 3,
        ..StreamConfig::default()
    };
    let mut bot = Bot::spawn(dir, seed, cfg)?;
    if let Some(item) = value("--plan") {
        plan(&bot, &item, 0);
        return Ok(());
    }
    bot.diary.loud = args.iter().any(|a| a == "--loud");
    let until = value("--until");
    let out = value("--out");
    let need = value("--need");
    let clock = Instant::now();
    for g in GOALS {
        bot.kept.clear();
        bot.chasing.clear();
        bot.sense.trips.clear();
        bot.deadline = bot.diary.all.total() + f64::from(g.minutes) * 60.0;
        let mut stuck = None;
        if g.era != "石器" {
            bot.kit();
        }
        for (item, n) in g.items {
            if let Err(e) = bot.get(item, *n) {
                stuck = Some(e);
                break;
            }
        }
        let leg = bot.diary.close(g.era, g.name, stuck);
        eprintln!(
            "{} {}：{} {}（真实 {:.0} 秒）",
            leg.era,
            leg.name,
            mw_autoplay::diary::clock(leg.tally.total()),
            leg.stuck.as_deref().unwrap_or("做到"),
            clock.elapsed().as_secs_f64()
        );
        // 每段都落盘，中途停掉也有记录可看。
        if let Some(path) = &out {
            std::fs::write(path, bot.diary.report(seed))
                .map_err(|e| format!("写不了 {path}：{e}"))?;
        }
        if until.as_deref() == Some(g.name) {
            break;
        }
    }
    bot.game.save()?;
    std::fs::write(dir.join("places.txt"), bot.places()).map_err(|e| e.to_string())?;
    if out.is_none() {
        println!("{}", bot.diary.report(seed));
    }
    let Some(need) = need else { return Ok(()) };
    match bot.diary.legs.iter().find(|l| l.name == need) {
        Some(l) => l
            .stuck
            .clone()
            .map_or(Ok(()), |e| Err(format!("没做到“{need}”：{e}"))),
        None => Err(format!("没有走到“{need}”这一步")),
    }
}

/// 打印一样东西的最省做法树。
fn plan(bot: &Bot, item: &str, depth: usize) {
    let pad = "  ".repeat(depth);
    let best = bot.book.ways(item).iter().min_by(|a, b| {
        bot.book
            .way_cost(&bot.items, a)
            .total_cmp(&bot.book.way_cost(&bot.items, b))
    });
    let Some(w) = best else {
        println!("{pad}{item}：没有来源");
        return;
    };
    println!(
        "{pad}{item}（约 {:.0} 秒）← {:?}",
        bot.book.cost(item),
        w.how
    );
    if depth < 12 {
        for (k, n) in &w.inputs {
            println!("{pad}  ×{n}");
            plan(bot, k, depth + 1);
        }
    }
}
