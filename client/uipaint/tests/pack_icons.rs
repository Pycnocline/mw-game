//! 物品图标用到才读：包的覆盖顺序、损坏文件的退路和现画补图。

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use mw_uipaint::PackIcons;

fn pack(tag: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("mw-icons-{tag}-{}", std::process::id()));
    fs::create_dir_all(dir.join("textures/item")).unwrap();
    for (name, bytes) in files {
        let path = dir.join("textures/item").join(format!("{name}.png"));
        fs::write(path, bytes).unwrap();
    }
    dir
}

fn png_bytes() -> Vec<u8> {
    let mut out = Vec::new();
    let mut encoder = png::Encoder::new(&mut out, 1, 1);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    let mut writer = encoder.write_header().unwrap();
    writer.write_image_data(&[1, 2, 3, 255]).unwrap();
    writer.finish().unwrap();
    out
}

#[test]
fn icons_load_on_first_use_and_fall_back_in_order() {
    let (items, _) = mw_sandbox::builtin().unwrap();
    let mut ids = items.ids();
    let (filed, broken, drawn) = (
        ids.next().unwrap(),
        ids.next().unwrap(),
        ids.next().unwrap(),
    );
    let name = |id| items.get(id).icon_name();
    let good = png_bytes();
    let below = pack(
        "below",
        &[(name(filed), &good[..]), (name(broken), &good[..])],
    );
    let above = pack("above", &[(name(broken), &b"not a png"[..])]);

    let ctx = egui::Context::default();
    let dirs: [&Path; 2] = [&below, &above];
    let dirs = dirs.map(Path::to_path_buf);
    let mut icons = PackIcons::load(&ctx, &dirs, &items);
    let calls = Rc::new(Cell::new(0));
    let counted = calls.clone();
    icons.fill(move |_| {
        counted.set(counted.get() + 1);
        Some((1, vec![255; 4]))
    });
    assert_eq!((icons.loaded(), calls.get()), (0, 0), "开局什么都不读");

    assert!(icons.has(filed) && icons.has(broken));
    assert_eq!(calls.get(), 0, "有文件的不现画");
    assert_eq!(icons.take_problems().len(), 1);

    assert!(icons.has(drawn) && icons.has(drawn));
    assert_eq!((icons.loaded(), calls.get()), (3, 1), "只画一次");
    fs::remove_dir_all(&below).unwrap();
    fs::remove_dir_all(&above).unwrap();
}
