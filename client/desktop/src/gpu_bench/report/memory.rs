//! 显存三张表：总量、按用途、区块网格页。

use super::tables::{header, row, MB};
use super::{purpose, Head, Series};
use std::fmt::Write;

fn mb(bytes: u64) -> String {
    format!("{:.1}", bytes as f64 / MB)
}

pub(super) fn tables(out: &mut String, head: &Head, series: &[Series]) {
    let _ = write!(
        out,
        "\n## 显存（视距 {} 区块）\n\n单位 MB，取每种配置在第一个机位的占用。\n\n",
        head.radius
    );
    // 每种完整配置一行；单项开关不改资源。
    let mut rows: Vec<&Series> = Vec::new();
    for s in series.iter().filter(|s| s.case.off.is_none()) {
        if s.memory.reserved > 0 && !rows.iter().any(|r| r.case == s.case) {
            rows.push(s);
        }
    }
    if rows.is_empty() {
        out.push_str("这个后端不提供显存明细。\n");
    } else {
        purposes(out, &rows);
    }
    pages(out, series);
    out.push_str(if head.transient_saves_memory {
        "\n这块显卡能让只在通道内用的画面（多重采样颜色、深度）不占显存。\n"
    } else {
        "\n这块显卡不能省掉只在通道内用的画面，多重采样颜色和深度要实占显存。\n"
    });
}

fn purposes(out: &mut String, rows: &[&Series]) {
    let named = |s: &Series| s.memory.groups.iter().map(|g| g.name.clone()).collect();
    let groups: Vec<String> = rows.first().map_or_else(Vec::new, |s| named(s));
    let mut head = vec![
        "配置".to_owned(),
        "已用".to_owned(),
        "向驱动要来".to_owned(),
    ];
    head.extend(groups.iter().map(|g| purpose(g).to_owned()));
    header(out, head);
    for s in rows {
        let mut cells = vec![s.case.key(), mb(s.memory.used), mb(s.memory.reserved)];
        cells.extend(s.memory.groups.iter().map(|g| mb(g.bytes)));
        row(out, cells);
    }
    let unsorted: Vec<_> = rows
        .iter()
        .flat_map(|s| s.memory.unsorted())
        .filter(|i| i.bytes as f64 > 0.1 * MB)
        .map(|i| i.name.as_str())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    if !unsorted.is_empty() {
        let _ = write!(out, "\n“其他”里较大的：{}。\n", unsorted.join("、"));
    }
}

/// 网格页按整页向显卡要，空着的部分是可以省的。
fn pages(out: &mut String, series: &[Series]) {
    out.push_str("\n### 区块网格页\n\n");
    let head = ["机位", "种类", "页数", "占用 MB", "真正用到 MB", "用到比例"];
    header(out, head.map(str::to_owned).into());
    let Some(first) = series.first() else {
        return;
    };
    for s in series.iter().filter(|s| s.case == first.case) {
        for (kind, p) in ["不透明", "半透明"].into_iter().zip(s.pages) {
            let share = p.used as f64 / p.reserved.max(1) as f64;
            let cells = [
                s.title.to_owned(),
                kind.to_owned(),
                p.pages.to_string(),
                mb(p.reserved),
                mb(p.used),
                format!("{:.0}%", share * 100.),
            ];
            row(out, cells);
        }
    }
}
