//! 命令行参数转成要跑的配置清单。

use super::case::{Case, Toggle};
use mw_graphics::voxel::pack::Tier;
use std::ffi::OsString;

const DEFAULT_RADIUS: usize = 9;
const MAX_RADIUS: usize = 32;
const DEFAULT_SIZE: [u32; 2] = [1920, 1080];
/// 2K 和 4K。
const MATRIX_SIZES: [[u32; 2]; 2] = [[2560, 1440], [3840, 2160]];
const MATRIX_SCALES: [f32; 3] = [1., 0.67, 0.5];

pub(super) struct Plan {
    pub cases: Vec<Case>,
    /// 整条路线走几遍。每遍各算一个中位数，几遍之间的差就是波动。
    pub rounds: usize,
    /// 每个机位每遍采样多少帧。
    pub samples: usize,
    /// 视距，单位区块。
    pub radius: i32,
    /// 只跑这些机位；空为全部。
    pub only: Vec<String>,
}

impl Plan {
    pub fn parse(args: &[OsString]) -> Result<Self, String> {
        let has = |key: &str| args.iter().any(|v| v == key);
        let value = |key: &str| {
            let i = args.iter().position(|v| v == key)?;
            Some(args.get(i + 1).map(|v| v.to_string_lossy().into_owned()))
        };
        let number = |key: &str, default: usize| match value(key) {
            None => Ok(default),
            Some(v) => v
                .and_then(|v| v.parse().ok())
                .filter(|n| *n > 0)
                .ok_or(format!("{key} 后面要跟一个正整数")),
        };
        let only = match value("--stations") {
            None => Vec::new(),
            Some(v) => v
                .ok_or("--stations 后面要跟机位名，用逗号隔开")?
                .split(',')
                .map(str::to_owned)
                .collect(),
        };
        let matrix = has("--matrix");
        let quick = matrix && has("--quick");
        let cases = if matrix {
            matrix_cases(quick)
        } else {
            let size = match value("--size") {
                None => DEFAULT_SIZE,
                Some(v) => v
                    .as_deref()
                    .and_then(parse_size)
                    .ok_or("--size 的格式应为 宽x高，如 2560x1440")?,
            };
            let tier = match (has("--top"), has("--high"), has("--low")) {
                (true, _, _) => Tier::Top,
                (_, true, _) => Tier::High,
                (_, _, true) => Tier::Low,
                _ => Tier::Baseline,
            };
            let base = Case::new(size, tier, 1., has("--glow"));
            let mut cases = vec![base.clone()];
            if has("--toggles") {
                cases.extend(toggled(&base));
            }
            cases
        };
        let radius = number("--radius", DEFAULT_RADIUS)?;
        if radius > MAX_RADIUS {
            return Err(format!("--radius 最大 {MAX_RADIUS}"));
        }
        Ok(Self {
            radius: radius as i32,
            cases,
            rounds: number(
                "--rounds",
                match (matrix, quick) {
                    (_, true) => 2,
                    (true, _) => 4,
                    _ => 5,
                },
            )?,
            samples: number("--samples", if matrix { 24 } else { 48 })?,
            only,
        })
    }
}

fn toggled(base: &Case) -> impl Iterator<Item = Case> + '_ {
    Toggle::ALL
        .into_iter()
        .filter(|t| t.applies(base.tier, base.glow))
        .map(|t| base.with(t))
}

/// 各尺寸、各档位、各渲染比例；高档和最高档缩小渲染时两种超分都测，再加单项开关。
/// `quick` 只留日常会用的组合：低和标准原生，高档和最高档原生与 67%。
fn matrix_cases(quick: bool) -> Vec<Case> {
    let mut cases = Vec::new();
    for tier in [Tier::Low, Tier::Baseline, Tier::High, Tier::Top] {
        let fancy = matches!(tier, Tier::High | Tier::Top);
        let scales: &[f32] = match (quick, fancy) {
            (false, _) => &MATRIX_SCALES,
            (true, true) => &MATRIX_SCALES[..2],
            (true, false) => &MATRIX_SCALES[..1],
        };
        for size in MATRIX_SIZES {
            for &scale in scales {
                let case = Case::new(size, tier, scale, fancy);
                if fancy && scale < 1. {
                    cases.push(case.clone());
                    cases.push(case.own_upscale());
                } else {
                    cases.push(case);
                }
            }
            if fancy && !quick {
                cases.extend(toggled(&Case::new(size, tier, 1., true)));
            }
        }
    }
    cases
}

fn parse_size(text: &str) -> Option<[u32; 2]> {
    let (w, h) = text.split_once('x')?;
    let (w, h) = (w.parse().ok()?, h.parse().ok()?);
    (w > 0 && h > 0).then_some([w, h])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plan(text: &str) -> Result<Plan, String> {
        let args: Vec<_> = text.split_whitespace().map(OsString::from).collect();
        Plan::parse(&args)
    }

    #[test]
    fn size_needs_two_positive_numbers() {
        assert_eq!(parse_size("2560x1440"), Some([2560, 1440]));
        assert_eq!(parse_size("0x1440"), None);
        assert_eq!(parse_size("2560"), None);
        assert!(plan("--size abc").is_err() && plan("--size").is_err());
    }

    #[test]
    fn matrix_covers_sizes_tiers_and_scales_without_repeats() {
        let p = plan("--matrix").unwrap();
        let mut keys: Vec<_> = p.cases.iter().map(Case::key).collect();
        assert_eq!(keys.iter().filter(|k| !k.contains("no_")).count(), 32);
        assert!(keys.contains(&"3840x2160/top+glow/67%/own".to_owned()));
        assert!(keys.contains(&"3840x2160/high+glow/no_msaa".to_owned()));
        assert!(!keys.contains(&"3840x2160/top+glow/no_msaa".to_owned()));
        keys.sort();
        keys.dedup();
        assert_eq!(keys.len(), p.cases.len(), "配置名不能重复，对比按它配对");
    }

    #[test]
    fn quick_matrix_skips_toggles_and_runs_fewer_rounds() {
        let p = plan("--matrix --quick").unwrap();
        assert_eq!((p.cases.len(), p.rounds), (16, 2));
        assert!(p.cases.iter().all(|c| c.off.is_none()));
    }

    #[test]
    fn toggles_follow_the_tier() {
        let count = |t: &str| plan(t).unwrap().cases.len();
        assert_eq!(count("--high --glow"), 1);
        assert!(count("--high --glow --toggles") > count("--toggles"));
        assert!(plan("--rounds 0").is_err());
        assert_eq!(plan("--radius 6").unwrap().radius, 6);
        assert!(plan("--radius 99").is_err());
    }
}
