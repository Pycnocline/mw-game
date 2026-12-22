//! 测试进度：子进程往标准错误打一行 `@progress 已完成 总量`，游戏里的测试页读它画进度条。
//!
//! 量按帧数算（含预热），移动路线的配置比静止机位长得多，这样进度条走得均匀。

use super::args::Plan;
use super::stations::Station;
use super::walk;

const PREFIX: &str = "@progress ";

pub(super) struct Progress {
    done: usize,
    total: usize,
}

impl Progress {
    pub(super) fn new(plan: &Plan, stations: &[&Station]) -> Self {
        let per_round: usize = stations
            .iter()
            .flat_map(|s| {
                let cases = plan.cases.iter().filter(|c| !(s.walk && c.off.is_some()));
                cases.map(|_| cost(if s.walk { walk::FRAMES } else { plan.samples }))
            })
            .sum();
        let me = Self {
            done: 0,
            total: per_round * plan.rounds,
        };
        me.report();
        me
    }

    pub(super) fn advance(&mut self, frames: usize) {
        self.done += cost(frames);
        self.report();
    }

    fn report(&self) {
        eprintln!("{PREFIX}{} {}", self.done, self.total);
    }
}

fn cost(frames: usize) -> usize {
    frames + super::route::WARMUP
}

/// 解析一行进度；不是进度行时为 `None`。
pub(crate) fn parse(line: &str) -> Option<(usize, usize)> {
    let (done, total) = line.strip_prefix(PREFIX)?.split_once(' ')?;
    Some((done.parse().ok()?, total.parse().ok()?))
}

#[cfg(test)]
mod tests {
    #[test]
    fn only_progress_lines_parse() {
        assert_eq!(super::parse("@progress 36 720"), Some((36, 720)));
        assert_eq!(super::parse("第 1/2 遍，机位 水面 完成"), None);
        assert_eq!(super::parse("@progress x 1"), None);
    }
}
