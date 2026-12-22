//! `--gpu-compare 旧.json 新.json [旧2.json]`：逐机位、逐配置、逐步骤对比，分清真的变化和波动。
//!
//! 判断办法：每份报告的每一项都有几遍各自的中位数。新的几遍全部低于（或高于）旧的几遍，
//! 并且差距超过最小门槛，才算有变化，否则写“分不清”。
//!
//! 两次运行之间机器状态会整体漂移（温度、频率、后台程序），同一个版本跑两次也可能完全分开。
//! 所以只有给了新版之后又跑的一份旧版，新版同时和前后两份旧版分开，才下确定的结论；
//! 只有两份时写“可能”。

use super::report::label;
use super::stats::{summary, CPU, FRAME};
use serde_json::Value;
use std::{fmt::Write, fs, path::Path};

/// 差距小于这两个门槛里较大的那个，一律当作没有变化。
const MIN_MS: f32 = 0.02;
const MIN_RATIO: f32 = 0.02;
/// 少于这么多遍就不下结论。
const MIN_BLOCKS: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Verdict {
    Faster,
    Slower,
    Unclear,
}

/// 从 `a` 到 `b` 的变化（毫秒，负数是变快）和结论。任何一边没有数据时为 `None`。
pub(super) fn judge(a: &[f32], b: &[f32]) -> Option<(f32, Verdict)> {
    let (old, new) = (summary(a.to_vec())?, summary(b.to_vec())?);
    let delta = new.p50 - old.p50;
    let low = |v: &[f32]| v.iter().copied().fold(f32::INFINITY, f32::min);
    let enough = a.len().min(b.len()) >= MIN_BLOCKS;
    let verdict = if !enough || delta.abs() < MIN_MS.max(old.p50 * MIN_RATIO) {
        Verdict::Unclear
    } else if new.max < low(a) {
        Verdict::Faster
    } else if low(b) > old.max {
        Verdict::Slower
    } else {
        Verdict::Unclear
    };
    Some((delta, verdict))
}

fn load(path: &Path) -> Result<Value, String> {
    let name = path.display();
    let text = fs::read_to_string(path).map_err(|e| format!("读不了 {name}：{e}"))?;
    let v: Value = serde_json::from_str(&text).map_err(|e| format!("{name} 不是报告：{e}"))?;
    if v["schema"] != "mw-game/gpu-bench/v2" {
        return Err(format!("{name} 不是这一版的显卡耗时报告"));
    }
    Ok(v)
}

fn blocks(series: &Value, column: &str) -> Vec<f32> {
    let list = series["ms"][column]["blocks"].as_array();
    let each = list.into_iter().flatten().filter_map(Value::as_f64);
    each.map(|v| v as f32).collect()
}

struct Row {
    place: String,
    pass: String,
    old: f32,
    delta: f32,
    verdict: Verdict,
}

/// `olds` 是同一个旧版的一份或两份报告，每项的几遍合在一起。
fn rows(olds: &[Value], new: &Value) -> (Vec<Row>, usize) {
    let list = |v: &Value| v["series"].as_array().cloned().unwrap_or_default();
    let before: Vec<_> = olds.iter().map(list).collect();
    let after = list(new);
    let mut rows = Vec::new();
    let mut unmatched = 0;
    for b in &after {
        let same = |a: &&Value| a["station"] == b["station"] && a["case"] == b["case"];
        let found: Option<Vec<_>> = before.iter().map(|o| o.iter().find(same)).collect();
        let Some(found) = found else {
            unmatched += 1;
            continue;
        };
        let text = |k: &str| b[k].as_str().unwrap_or("?").to_owned();
        let passes = b["ms"].as_object().into_iter().flat_map(|m| m.keys());
        for pass in passes {
            let x: Vec<f32> = found.iter().flat_map(|a| blocks(a, pass)).collect();
            let y = blocks(b, pass);
            if let Some((delta, verdict)) = judge(&x, &y) {
                rows.push(Row {
                    place: format!("{} | {}", text("case"), text("station")),
                    pass: pass.clone(),
                    old: summary(x).map_or(0., |s| s.p50),
                    delta,
                    verdict,
                });
            }
        }
    }
    (rows, unmatched)
}

/// `sure`：有前后两份旧版夹着，排除了整段漂移。
fn line(out: &mut String, r: &Row, sure: bool) {
    let word = match (r.verdict, sure) {
        (Verdict::Faster, true) => "变快",
        (Verdict::Slower, true) => "**变慢**",
        (Verdict::Faster, false) => "可能变快",
        (Verdict::Slower, false) => "可能变慢",
        (Verdict::Unclear, _) => "分不清",
    };
    let percent = if r.old > 0. {
        format!("{:+.1}%", r.delta / r.old * 100.)
    } else {
        "—".into()
    };
    let _ = writeln!(
        out,
        "| {} | {} | {:.2} | {:.2} | {:+.2} | {percent} | {word} |",
        r.place,
        label(&r.pass),
        r.old,
        r.old + r.delta,
        r.delta
    );
}

fn markdown(olds: &[Value], new: &Value) -> String {
    let (rows, unmatched) = rows(olds, new);
    let sure = olds.len() > 1;
    let mut out = String::from("# 两次显卡耗时对比\n\n");
    let field = |v: &Value, k: &str| v[k].as_str().unwrap_or("?").to_owned();
    let builds: Vec<_> = olds.iter().map(|o| field(o, "build")).collect();
    let _ = writeln!(
        out,
        "旧版 {}，新版 {}。",
        builds.join("、"),
        field(new, "build")
    );
    if !sure {
        out.push_str(
            "\n> 只有两份报告，排除不了两次运行之间的整体漂移，所以结论都写“可能”。\
             要确定，请再跑一次旧版，作为第三个参数。\n",
        );
    } else if builds.iter().any(|b| *b != builds[0]) {
        out.push_str("\n> 两份旧版的版本号不同，它们应当是同一个版本。\n");
    }
    for (key, title) in [
        ("adapter", "显卡"),
        ("driver", "驱动"),
        ("backend", "图形后端"),
    ] {
        if let Some(old) = olds.iter().find(|o| o[key] != new[key]) {
            let (a, b) = (field(old, key), field(new, key));
            let _ = writeln!(out, "\n> 两次的{title}不同（{a} 与 {b}），数字不能直接比。");
        }
    }
    if unmatched > 0 {
        let _ = writeln!(out, "\n> 新报告里有 {unmatched} 项旧报告没有，已跳过。");
    }
    const HEAD: &str = "| 配置 | 机位 | 步骤 | 旧 | 新 | 变化 | 比例 | 结论 |\n\
                        | --- | --- | --- | --- | --- | --- | --- | --- |\n";
    let whole = |r: &&Row| r.pass == FRAME || r.pass == CPU;
    out.push_str("\n## 整帧\n\n单位毫秒，几遍的中位数。\n\n");
    out.push_str(HEAD);
    rows.iter()
        .filter(whole)
        .for_each(|r| line(&mut out, r, sure));
    let mut steps: Vec<_> = rows.iter().filter(|r| !whole(r)).collect();
    steps.retain(|r| r.verdict != Verdict::Unclear);
    steps.sort_by(|a, b| b.delta.abs().total_cmp(&a.delta.abs()));
    out.push_str("\n## 有变化的步骤\n\n变化大的在前。\n\n");
    if steps.is_empty() {
        out.push_str("没有。\n");
    } else {
        out.push_str(HEAD);
        steps.iter().for_each(|r| line(&mut out, r, sure));
    }
    out
}

/// `again` 是新版之后又跑的一份旧版。结果印在标准输出，并写到新报告旁边的 `gpu-compare.md`。
pub fn run(old: &Path, new: &Path, again: Option<&Path>) -> Result<(), String> {
    let olds = [Some(old), again].into_iter().flatten();
    let olds: Vec<_> = olds.map(load).collect::<Result<_, _>>()?;
    let md = markdown(&olds, &load(new)?);
    let out = new.with_file_name("gpu-compare.md");
    fs::write(&out, &md).map_err(|e| format!("写入对比失败：{e}"))?;
    println!("{md}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_separated_and_large_changes_count() {
        let j = |a: &[f32], b: &[f32]| judge(a, b).unwrap().1;
        assert_eq!(
            j(&[5., 5.1, 5.2, 5.2], &[4., 4.1, 4.2, 4.2]),
            Verdict::Faster
        );
        assert_eq!(
            j(&[4., 4.1, 4.2, 4.2], &[5., 5.1, 5.2, 5.2]),
            Verdict::Slower
        );
        assert_eq!(
            j(&[5., 5.1, 5.2, 6.], &[4., 4.1, 4.2, 5.05]),
            Verdict::Unclear,
            "有重叠"
        );
        assert_eq!(j(&[5.; 4], &[4.95; 4]), Verdict::Unclear, "差得太少");
        assert_eq!(j(&[5.; 3], &[1.; 3]), Verdict::Unclear, "遍数不够");
        assert_eq!(judge(&[], &[1.]), None);
    }

    fn report(adapter: &str, sky: f32) -> Value {
        json!({"schema": "mw-game/gpu-bench/v2", "adapter": adapter, "build": "x", "series": [{
            "station": "pool", "case": "1x1/high",
            "ms": {"frame": {"blocks": [9., 9., 9., 9.]}, "sky": {"blocks": [sky, sky, sky, sky]}},
        }]})
    }

    #[test]
    fn report_names_the_changed_step_and_warns_about_other_hardware() {
        let md = markdown(&[report("甲", 2.), report("甲", 2.)], &report("乙", 3.));
        assert!(md.contains("两次的显卡不同"), "{md}");
        assert!(
            md.contains("| 天空 | 2.00 | 3.00 | +1.00 | +50.0% | **变慢** |"),
            "{md}"
        );
        let same = markdown(&[report("甲", 2.)], &report("甲", 2.));
        assert!(same.contains("没有。"));
    }

    #[test]
    fn drift_between_runs_is_not_reported_as_a_change() {
        let one = markdown(&[report("甲", 2.)], &report("甲", 3.));
        assert!(
            one.contains("可能变慢") && !one.contains("**变慢**"),
            "{one}"
        );
        // 新版夹在两份旧版中间：机器在漂移，不是版本的差别。
        let olds = [report("甲", 2.), report("甲", 4.)];
        let md = markdown(&olds, &report("甲", 3.));
        assert!(!md.contains("变慢") && !md.contains("变快"), "{md}");
    }
}
