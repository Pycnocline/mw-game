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

#[test]
fn paired_inputs_are_training_only() {
    use mw_lab_reconstruction::{export_with, scenes::Route, Options};
    let message = export_with(
        Path::new("."),
        Settings {
            display: [464, 256],
            frames: 2,
            grid: 2,
        },
        Split::Validation,
        Scene::Rain,
        23,
        Route::Motion,
        Options {
            paired: true,
            extra: false,
        },
    )
    .unwrap_err();
    assert!(message.contains("训练集"));
}

#[test]
#[ignore = "需要支持通用算法的离屏图形设备和源码目录"]
fn paired_export_keeps_training_target_and_omits_own_baseline() {
    use mw_lab_reconstruction::{export_with, scenes::Route, Options};
    let root = std::env::temp_dir().join(format!("mw-paired-training-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    for (folder, paired) in [("reference", false), ("paired", true)] {
        let out = root.join(folder);
        export_with(
            &out,
            Settings {
                display: [464, 256],
                frames: 2,
                grid: 2,
            },
            Split::Train,
            Scene::Rain,
            22,
            Route::Motion,
            Options {
                paired,
                extra: true,
            },
        )
        .unwrap();
        let relative = format!("train/rain/{}-walk", (1u64 << 61) + 22);
        let seq = out.join(&relative);
        let manifest: Value =
            serde_json::from_slice(&fs::read(seq.join("manifest.json")).unwrap()).unwrap();
        assert_eq!(manifest["extra"], true);
        assert_eq!(manifest["paired"], paired);
        for i in ["0000", "0001"] {
            let frame = seq.join(i);
            assert!(!frame.join("own.rgba16f").exists());
            let input = frame.join("general.rgba16f");
            assert_eq!(input.exists(), paired);
            if paired {
                let bytes = fs::read(input).unwrap();
                assert_eq!(bytes.len(), 464 * 256 * 8);
                assert!(bytes.iter().any(|&b| b != 0));
                let original = root.join("reference").join(&relative).join(i);
                for file in [
                    "color.rgba16f",
                    "depth.f32",
                    "motion.rg16f",
                    "reactive.r8",
                    "reference.rgb32f",
                ] {
                    assert!(
                        fs::read(frame.join(file)).unwrap()
                            == fs::read(original.join(file)).unwrap(),
                        "{file}"
                    );
                }
            }
        }
    }
    fs::remove_dir_all(root).unwrap();
}
