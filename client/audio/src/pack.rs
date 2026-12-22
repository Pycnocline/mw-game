//! 默认资源包里的音效文件：全部由 [`crate::synth`] 程序合成，不含任何外部素材。
//! `gen_pack` 示例把它们写进 `assets/packs/default/sounds/`，测试核对仓库里的文件与这里一致。

use crate::{synth, Sound, Surface};

const SURFACES: [Surface; 8] = [
    Surface::Stone,
    Surface::Dirt,
    Surface::Grass,
    Surface::Sand,
    Surface::Wood,
    Surface::Metal,
    Surface::Glass,
    Surface::Water,
];

/// 每个音效名有几个变体文件。脚步两个，左右脚各一。
fn variants(key: &str) -> u32 {
    if key.starts_with("step.") {
        2
    } else {
        1
    }
}

/// 默认包里所有音效名。
pub fn keys() -> Vec<String> {
    let mut keys = Vec::new();
    for s in SURFACES {
        for make in [Sound::Step, Sound::Dig, Sound::Break, Sound::Place] {
            keys.push(make(s).key());
        }
    }
    keys.extend(
        [
            Sound::Land,
            Sound::Splash,
            Sound::Hurt,
            Sound::Death,
            Sound::Eat,
            Sound::Click,
            Sound::Rain,
            Sound::Thunder,
            Sound::Horn,
            Sound::Bell,
        ]
        .map(Sound::key),
    );
    keys
}

fn file_name(key: &str, n: u32) -> String {
    format!("{}_{}.wav", key.replace('.', "_"), n + 1)
}

/// 默认包的全部文件：`(相对资源包目录的路径, 内容)`，含 `sounds.txt`。
pub fn default_pack() -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut table = String::from(
        "# 音效名 = 文件（轮流播放）。文件由 mw-audio 的 gen_pack 合成，可整体替换。\n",
    );
    for key in keys() {
        let names: Vec<String> = (0..variants(&key)).map(|n| file_name(&key, n)).collect();
        for (n, name) in names.iter().enumerate() {
            let clip = synth::placeholder_variant(&key, n as u32);
            files.push((format!("sounds/{name}"), clip.to_wav()));
        }
        table.push_str(&format!("{key} = {}\n", names.join(", ")));
    }
    files.push(("sounds.txt".to_string(), table.into_bytes()));
    files
}
