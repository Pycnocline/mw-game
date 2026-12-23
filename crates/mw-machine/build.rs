//! 把 `data/bodies/` 下的分层图和 `data/shapes/` 下的外形各按文件名接成一份，
//! 供 `src/machine_bodies.rs`、`src/machine_shapes.rs` 编进程序。

use std::{env, fs, path::PathBuf};

fn main() {
    for name in ["bodies", "shapes"] {
        join(name);
    }
}

fn join(name: &str) {
    let folder = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap())
        .join("data")
        .join(name);
    println!("cargo:rerun-if-changed={}", folder.display());
    let mut files: Vec<_> = fs::read_dir(&folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|e| e == "txt"))
        .collect();
    files.sort();
    let texts = files.iter().map(|path| fs::read_to_string(path).unwrap());
    let all = texts.collect::<Vec<_>>().join("\n");
    let out = PathBuf::from(env::var("OUT_DIR").unwrap()).join(format!("{name}.txt"));
    fs::write(out, all).unwrap();
}
