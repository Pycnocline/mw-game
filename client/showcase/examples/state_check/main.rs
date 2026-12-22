//! 找分歧：同一份存档用两种推进方式各跑一遍，指出从哪一刻、哪个系统开始不一样。
//! 工业约定是“相同输入在不同更新频率和线程数下结果一致”，这里拿真实存档核对它。
//!
//! cargo run --release --locked -p mw-showcase --example state_check -- --world 存档目录 \
//!     --seconds 60 --a 20x1 --b 60x4
//! 推进方式写成“每秒帧数x工业线程数”。存档会先复制一份，原档不动。
//! 返回码：0 一致，1 出错，3 不一致。

mod diff;
mod run;

use diff::{first_difference, moved, Track};
use run::{Options, Pace, Window};
use std::process::ExitCode;

/// 先粗查一遍，再在出问题的那一段里细查。
const COARSE_MS: u64 = 1000;
const FINE_MS: u64 = 50;

fn check(o: &Options) -> Result<bool, String> {
    let both = |window: Window| -> Result<[Track; 2], String> {
        Ok([run::track(o, o.a, window)?, run::track(o, o.b, window)?])
    };
    let whole = Window {
        from: 0,
        to: o.seconds * 1000,
        every: COARSE_MS,
    };
    let [a, b] = both(whole)?;
    let Some(coarse) = first_difference(&a, &b) else {
        println!("一致：{} 秒，每 {COARSE_MS} 毫秒核对一次", o.seconds);
        println!(
            "{} 个系统，其中 {} 个在这段时间里有变化",
            a[0].1.len(),
            moved(&a)
        );
        return Ok(true);
    };
    let from = coarse.at_ms.saturating_sub(COARSE_MS);
    let [a, b] = both(Window {
        from,
        to: coarse.at_ms,
        every: FINE_MS,
    })?;
    // 细查没有重现，说明同一种推进方式自己就不稳定，照实报告粗查的结果。
    let fine = first_difference(&a, &b);
    if fine.is_none() {
        println!("细查没有重现，同一种推进方式每次跑的结果可能就不同。下面是粗查的结果。");
    }
    fine.unwrap_or(coarse).print(o.a, o.b);
    Ok(false)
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
