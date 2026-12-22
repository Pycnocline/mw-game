//! 分区坐标说明：随世界一起放进压缩包，开发者按它传送。

use crate::ZoneReport;
use std::fmt::Write;

/// 生成 Markdown 说明。`commit` 是构建所用提交，`pending` 是尚无分区的玩法包。
pub fn render(commit: &str, zones: &[ZoneReport], pending: &[String]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# 展示测试世界\n");
    let _ = writeln!(
        out,
        "构建提交：{commit}。超平坦，出生点在原点，各分区向东依次排开，核电站样板厂区在出生点北面。\n"
    );
    let _ = writeln!(out, "| 分区 | 坐标 | 说明 |\n| --- | --- | --- |");
    for z in zones {
        let [x, y, zz] = z.center;
        let _ = writeln!(out, "| {} | {x} {y} {zz} | {} |", z.id, z.title);
    }
    for z in zones {
        let _ = writeln!(out, "\n## {}\n", z.id);
        for l in &z.lines {
            let _ = writeln!(out, "- {l}");
        }
    }
    if !pending.is_empty() {
        let _ = writeln!(out, "\n## 暂无分区的玩法包\n");
        for p in pending {
            let _ = writeln!(out, "- {p}");
        }
    }
    out
}
