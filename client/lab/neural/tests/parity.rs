//! 显卡推理和训练代码对同一段画面的核对。要先用 `parity.py` 造样本，所以默认忽略：
//! `MW_NEURAL_CLIP=段目录 cargo test -p mw-lab-neural --test parity -- --ignored --nocapture`
//! `MW_NEURAL_WEIGHTS` 可换权重文件，缺省用编进程序的那份。

use mw_lab_neural::{Weights, BUILTIN};
use std::path::{Path, PathBuf};

mod rig;

fn floats(file: &Path) -> Vec<f32> {
    let bytes = std::fs::read(file).unwrap();
    bytes
        .chunks_exact(4)
        .map(|b| f32::from_le_bytes(b.try_into().unwrap()))
        .collect()
}

#[test]
#[ignore = "要训练代码造的样本"]
fn matches_the_training_code() {
    let clip = PathBuf::from(std::env::var_os("MW_NEURAL_CLIP").expect("缺 MW_NEURAL_CLIP"));
    let bytes = match std::env::var_os("MW_NEURAL_WEIGHTS") {
        Some(path) => std::fs::read(path).unwrap(),
        None => BUILTIN.to_vec(),
    };
    let weights = Weights::parse(&bytes).unwrap();
    let meta: serde_json::Value =
        serde_json::from_slice(&std::fs::read(clip.join("manifest.json")).unwrap()).unwrap();
    let rig = rig::Rig::new(&meta);
    let mut net = rig.net(&weights);
    let mut worst = 0f64;
    for (i, frame) in meta["frames"].as_array().unwrap().iter().enumerate() {
        let dir = clip.join(format!("{i:04}"));
        let got = rig.run(&mut net, &dir, &meta, frame);
        let want = floats(&dir.join("expect.f32"));
        assert_eq!(got.len(), want.len());
        let mut sum = 0.;
        let mut far = 0usize;
        for (a, b) in got.iter().zip(&want) {
            let d = f64::from((a - b).abs());
            sum += d;
            far += usize::from(d > 0.02);
        }
        let mean = sum / want.len() as f64;
        let share = far as f64 / want.len() as f64;
        println!("帧 {i}：平均绝对差 {mean:.6}，超过 0.02 的占 {share:.6}");
        worst = worst.max(mean);
    }
    let error = pollster::block_on(rig.scope_error());
    assert!(error.is_none(), "{error:?}");
    assert!(worst < 0.002, "和训练代码差得太多：{worst}");
}
