//! 可选的真实设备回归。覆盖不满足行对齐的宽度、时序、历史重置和重复生成。
use mw_lab_reconstruction::{
    export_scene,
    scenes::{Scene, Split},
    Settings,
};
use serde_json::Value;
use std::{fs, path::Path};

fn verify(path: &Path) -> Vec<Vec<u8>> {
    let data: Value =
        serde_json::from_slice(&fs::read(path.join("manifest.json")).unwrap()).unwrap();
    assert_eq!(data["render"], serde_json::json!([232, 128]));
    assert_eq!(data["reference_spp"], 4);
    let frames = data["frames"].as_array().unwrap();
    assert_eq!(frames.len(), 2);
    assert_eq!(frames[0]["reset"], true);
    assert_eq!(frames[0]["exposure"], 1.);
    assert_eq!(frames[1]["reset"], false);
    assert_ne!(frames[0]["jitter"], frames[1]["jitter"]);
    let mut planes = Vec::new();
    for i in 0..2 {
        let dir = path.join(format!("{i:04}"));
        for (name, bytes) in [
            ("color.rgba16f", 8),
            ("motion.rg16f", 4),
            ("depth.f32", 4),
            ("reactive.r8", 1),
            ("reference.rgb32f", 4 * 12),
        ] {
            let raw = fs::read(dir.join(name)).unwrap();
            assert_eq!(raw.len(), 232 * 128 * bytes);
            if name == "reactive.r8" || (name == "motion.rg16f" && i == 1) {
                assert!(raw.iter().any(|n| *n != 0));
            }
            planes.push(raw);
        }
        assert!(!dir.join("own.rgba16f").exists());
        assert!(!dir.join("general.rgba16f").exists());
    }
    planes
}

#[test]
#[ignore = "需要离屏图形设备和源码目录"]
fn repeatable_rain_with_tight_rows_and_no_training_baselines() {
    let root = std::env::temp_dir().join(format!("mw-training-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let run = |folder: &Path| {
        export_scene(
            folder,
            Settings {
                display: [464, 256],
                frames: 2,
                grid: 2,
            },
            Split::Train,
            Scene::Rain,
            23,
        )
    };
    let mut copies = Vec::new();
    for sub in ["one", "two"] {
        let dir = root.join(sub);
        run(&dir).unwrap();
        let seq = dir.join(format!("train/rain/{}-walk", (1u64 << 61) + 23));
        copies.push(verify(&seq));
        assert!(run(&dir).is_err());
    }
    assert!(copies[0] == copies[1]);
    fs::remove_dir_all(root).unwrap();
}
