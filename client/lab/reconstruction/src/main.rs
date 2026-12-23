//! 从内置小场景离屏导出训练或验证序列，不接受自定义存档。
#![warn(missing_docs)]

use mw_lab_reconstruction::{
    export_with,
    scenes::{Route, Scene, Split},
    Options, Settings,
};
use std::{env, path::Path};

const USAGE: &str =
    "用法：mw-lab-reconstruction 输出目录 train|validation 场景|all 基础种子 宽x高 帧数 4|16 [--motion|--stress] [--paired] [--extra]";

fn run(args: &[String]) -> Result<(), String> {
    let [root, split, scene, seed, size, frames, spp, flags @ ..] = args else {
        return Err(USAGE.into());
    };
    let mut route = Route::Original;
    let mut options = Options::default();
    for flag in flags {
        match flag.as_str() {
            "--motion" if route == Route::Original => route = Route::Motion,
            "--stress" if route == Route::Original => route = Route::Stress,
            "--paired" if !options.paired => options.paired = true,
            "--extra" if !options.extra => options.extra = true,
            _ => return Err(USAGE.into()),
        }
    }
    let split = match split.as_str() {
        "train" => Split::Train,
        "validation" => Split::Validation,
        _ => return Err(USAGE.into()),
    };
    let seed = seed.parse().map_err(|_| "种子须为非负整数")?;
    let (width, height) = size.split_once('x').ok_or(USAGE)?;
    let settings = Settings {
        display: [
            width.parse().map_err(|_| USAGE)?,
            height.parse().map_err(|_| USAGE)?,
        ],
        frames: frames.parse().map_err(|_| USAGE)?,
        grid: match spp.as_str() {
            "4" => 2,
            "16" => 4,
            _ => return Err(USAGE.into()),
        },
    };
    if scene != "all" && !Scene::ALL.iter().any(|s| s.name() == scene) {
        return Err("场景须为 meadow、rain、workshop、turn 或 all".into());
    }
    for s in Scene::ALL {
        if scene == "all" || s.name() == scene {
            export_with(Path::new(root), settings, split, s, seed, route, options)?;
        }
    }
    Ok(())
}

fn main() -> Result<(), String> {
    run(&env::args().skip(1).collect::<Vec<_>>())
}
