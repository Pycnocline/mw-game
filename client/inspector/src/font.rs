//! 中文字体：先找随包的，再找系统的。

use std::path::PathBuf;

const BUNDLED: &str = "assets/fonts/cjk.ttf";
const SYSTEM: [&str; 6] = [
    "C:/Windows/Fonts/msyh.ttc",
    "C:/Windows/Fonts/simhei.ttf",
    "/System/Library/Fonts/PingFang.ttc",
    "/System/Library/Fonts/STHeiti Light.ttc",
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",
];

/// 找不到时保留默认字体，中文会显示成方框。
pub fn install(ctx: &egui::Context) {
    let starts = [std::env::current_dir().ok(), std::env::current_exe().ok()];
    let bundled = starts.iter().flatten().flat_map(|p| p.ancestors());
    let mut paths = bundled
        .map(|d| d.join(BUNDLED))
        .chain(SYSTEM.map(PathBuf::from));
    let Some(bytes) = paths.find_map(|p| std::fs::read(p).ok()) else {
        eprintln!("找不到中文字体 {BUNDLED}");
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    let data = egui::FontData::from_owned(bytes);
    fonts.font_data.insert("cjk".to_owned(), data.into());
    for family in fonts.families.values_mut() {
        family.push("cjk".to_owned());
    }
    ctx.set_fonts(fonts);
}
