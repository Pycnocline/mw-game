//! 把默认音效写进资源包目录：`cargo run -p mw-audio --example gen_pack -- ../assets/packs/default`

use std::{env, fs, path::Path};

fn main() {
    let dir = env::args().nth(1).expect("用法：gen_pack <资源包目录>");
    for (path, bytes) in mw_audio::pack::default_pack() {
        let full = Path::new(&dir).join(&path);
        fs::create_dir_all(full.parent().unwrap()).unwrap();
        fs::write(&full, bytes).unwrap();
    }
}
