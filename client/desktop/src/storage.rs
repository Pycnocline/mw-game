use mw_scene::world::World;
use std::{
    env, fs,
    io::{self, Write},
    path::PathBuf,
};

fn directory() -> Result<PathBuf, String> {
    if let Some(path) = env::var_os("MW_SAVE_DIR") {
        return Ok(path.into());
    }
    let root = if cfg!(windows) {
        env::var_os("LOCALAPPDATA").map(PathBuf::from)
    } else {
        env::var_os("HOME").map(|home| PathBuf::from(home).join("Library/Application Support"))
    };
    root.map(|p| p.join("mw-game"))
        .ok_or_else(|| "找不到存档目录".into())
}

/// 体素世界的存档目录，与旧工场存档分开。设了 `MW_NO_SAVE` 时不存档。
pub fn voxel_world_dir() -> Option<PathBuf> {
    if env::var_os("MW_NO_SAVE").is_some() {
        return None;
    }
    directory().ok().map(|d| d.join("voxel-world"))
}

fn write(dir: PathBuf, name: &str, contents: &str) -> io::Result<()> {
    fs::create_dir_all(&dir)?;
    let temp = dir.join(format!("{name}-{}.tmp", std::process::id()));
    let mut file = fs::File::create(&temp)?;
    file.write_all(contents.as_bytes())?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp, dir.join(format!("{name}.json")))
}

pub fn save(w: &World) -> Result<(), String> {
    write(directory()?, "workshop", &w.save())
        .map_err(|_| "保存失败，请检查磁盘空间和目录权限".into())
}

/// 体素世界里的玩家物品和游戏模式，放在体素世界存档目录里。没有存档目录时不存。
pub fn save_voxel_player(text: &str) -> Result<(), String> {
    match voxel_world_dir() {
        Some(dir) => write(dir, "player", text).map_err(|_| "保存背包失败".into()),
        None => Ok(()),
    }
}

pub fn load_voxel_player() -> Option<String> {
    fs::read_to_string(voxel_world_dir()?.join("player.json")).ok()
}

/// 玩家物品和游戏模式，与工场存档分开存放。
pub fn save_player(text: &str) -> Result<(), String> {
    write(directory()?, "player", text).map_err(|_| "保存背包失败".into())
}

/// 没有玩家存档时返回 `None`，旧存档照常能读。
pub fn load_player() -> Option<String> {
    fs::read_to_string(directory().ok()?.join("player.json")).ok()
}

pub fn load() -> Result<World, String> {
    let text = fs::read_to_string(directory()?.join("workshop.json"))
        .map_err(|_| "找不到存档或无法读取".to_string())?;
    World::restore(&text)
}

/// 设置文件缺失或损坏时返回默认值，并在后者时把原因交给调用方记录。
pub fn load_settings() -> (mw_ui::Settings, Option<String>) {
    let Ok(dir) = directory() else {
        return (Default::default(), None);
    };
    match fs::read_to_string(dir.join("settings.json")) {
        Err(_) => (Default::default(), None),
        Ok(text) => match mw_ui::Settings::from_json(&text) {
            Ok(settings) => (settings, None),
            Err(e) => (
                Default::default(),
                Some(format!("设置文件无法读取，已用默认设置：{e}")),
            ),
        },
    }
}

pub fn save_settings(settings: &mw_ui::Settings) -> Result<(), String> {
    let dir = directory()?;
    let write = || -> io::Result<()> {
        fs::create_dir_all(&dir)?;
        let temp = dir.join(format!("settings-{}.tmp", std::process::id()));
        fs::write(&temp, settings.to_json())?;
        fs::rename(temp, dir.join("settings.json"))
    };
    write().map_err(|_| "设置保存失败，请检查磁盘空间和目录权限".into())
}

pub fn fonts(ctx: &egui::Context) {
    let mut paths: Vec<PathBuf> = env::var_os("MW_FONT")
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if let Some(root) = env::var_os("WINDIR") {
        let dir = PathBuf::from(root).join("Fonts");
        paths.extend(
            [
                "msyh.ttc",
                "msyh.ttf",
                "simhei.ttf",
                "simsun.ttc",
                "msjh.ttc",
                "YuGothM.ttc",
            ]
            .map(|f| dir.join(f)),
        );
    }
    let dir = PathBuf::from("/System/Library/Fonts");
    paths.extend(
        [
            "PingFang.ttc",
            "STHeiti Light.ttc",
            "Hiragino Sans GB.ttc",
            "STHeiti Medium.ttc",
        ]
        .map(|f| dir.join(f)),
    );
    let Some(bytes) = paths.into_iter().find_map(|p| fs::read(p).ok()) else {
        eprintln!("Set MW_FONT to a font with Chinese characters.");
        return;
    };
    let mut fonts = egui::FontDefinitions::default();
    fonts
        .font_data
        .insert("cjk".to_owned(), egui::FontData::from_owned(bytes).into());
    for family in fonts.families.values_mut() {
        family.push("cjk".to_owned());
    }
    ctx.set_fonts(fonts);
}
