//! 把 `gpu-bench.json` 归成给玩家看的几行：每种画面设置在各尺寸下的平均帧数。
//!
//! 帧数按各机位显卡整帧耗时中位数的平均算，只含画面，不含界面和游戏运算。单项开关不列。

use serde_json::Value;

/// 一种画面设置。`fps` 按尺寸从小到大排，缺的为 `None`。
#[derive(Debug, PartialEq)]
pub(crate) struct Row {
    /// `low`、`standard`、`high`、`top`。
    pub tier: String,
    /// 渲染比例，百分比。
    pub scale: u32,
    pub own: bool,
    pub fps: Vec<Option<f64>>,
}

#[derive(Debug, PartialEq)]
pub(crate) struct Summary {
    pub adapter: String,
    /// 出现过的画面尺寸，从小到大。
    pub sizes: Vec<[u32; 2]>,
    pub rows: Vec<Row>,
}

struct Key {
    size: [u32; 2],
    tier: String,
    scale: u32,
    own: bool,
}

/// 读配置名，如 `3840x2160/high+glow/67%/own`；单项开关返回 `None`。
fn key(text: &str) -> Option<Key> {
    let mut parts = text.split('/');
    let (w, h) = parts.next()?.split_once('x')?;
    let tier = parts.next()?.trim_end_matches("+glow").to_owned();
    let mut key = Key {
        size: [w.parse().ok()?, h.parse().ok()?],
        tier,
        scale: 100,
        own: false,
    };
    for part in parts {
        match part.strip_suffix('%') {
            Some(n) => key.scale = n.parse().ok()?,
            None if part == "own" => key.own = true,
            None => return None,
        }
    }
    Some(key)
}

pub(crate) fn parse(json: &str) -> Result<Summary, String> {
    let root: Value = serde_json::from_str(json).map_err(|e| e.to_string())?;
    let series = root["series"].as_array().ok_or("报告里没有数据")?;
    let entries: Vec<(Key, Option<f64>)> = series
        .iter()
        .filter_map(|s| {
            let ms = s["ms"][super::stats::FRAME]["p50"].as_f64();
            Some((key(s["case"].as_str()?)?, ms))
        })
        .collect();
    let mut sizes: Vec<[u32; 2]> = entries.iter().map(|(k, _)| k.size).collect();
    sizes.sort_unstable();
    sizes.dedup();
    let mut rows: Vec<Row> = Vec::new();
    for (k, _) in &entries {
        let seen = rows
            .iter()
            .any(|r| (&r.tier, r.scale, r.own) == (&k.tier, k.scale, k.own));
        if seen {
            continue;
        }
        let fps = sizes.iter().map(|&size| {
            let same = entries.iter().filter(|(e, _)| {
                (e.size, &e.tier, e.scale, e.own) == (size, &k.tier, k.scale, k.own)
            });
            let ms: Vec<f64> = same.filter_map(|(_, ms)| *ms).collect();
            let mean = ms.iter().sum::<f64>() / ms.len() as f64;
            (mean > 0.).then(|| 1000. / mean)
        });
        rows.push(Row {
            tier: k.tier.clone(),
            scale: k.scale,
            own: k.own,
            fps: fps.collect(),
        });
    }
    let adapter = root["adapter"].as_str().unwrap_or_default().to_owned();
    Ok(Summary {
        adapter,
        sizes,
        rows,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn series(case: &str, ms: f64) -> String {
        format!(r#"{{"case":"{case}","ms":{{"frame":{{"p50":{ms}}}}}}}"#)
    }

    #[test]
    fn rows_average_stations_and_skip_toggles() {
        let list = [
            series("3840x2160/high+glow/67%/own", 10.),
            series("2560x1440/high+glow/67%/own", 4.),
            series("2560x1440/high+glow/67%/own", 6.),
            series("2560x1440/high+glow/no_msaa", 1.),
            series("2560x1440/low", 2.),
        ];
        let json = format!(r#"{{"adapter":"卡","series":[{}]}}"#, list.join(","));
        let got = parse(&json).unwrap();
        assert_eq!(got.sizes, [[2560, 1440], [3840, 2160]]);
        assert_eq!(got.rows.len(), 2);
        assert_eq!(got.rows[0].fps, [Some(200.), Some(100.)]);
        assert!(got.rows[0].own && got.rows[0].scale == 67);
        assert_eq!(got.rows[1].fps, [Some(500.), None]);
    }
}
