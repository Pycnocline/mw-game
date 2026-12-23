//! 截图里的第一人称手：`MW_HAND=torch` 让镜头拿着某样物品（写 `empty` 是空手）；
//! `MW_HAND_FILM=目录` 按固定脚本换东西、挥动、吃东西，逐帧存成 PNG 供拼成短片。

use crate::hand::{Hand, View};
use mw_graphics::Renderer;
use mw_items::ItemStack;
use mw_play::VoxelGame;
use mw_scene::scene::Frame;
use mw_scene::voxel::held::Input;
use std::path::Path;

/// 短片的帧率。
pub const FPS: f32 = 24.;

/// 短片里的一段：拿什么、多少秒、是否一直挥、是否在吃。
const SCRIPT: [(&str, f32, bool, bool); 8] = [
    ("empty", 0.8, false, false),
    ("empty", 0.7, true, false),
    ("torch", 1.2, false, false),
    ("iron_sword", 0.6, false, false),
    ("iron_sword", 1.0, true, false),
    ("stone", 1.0, false, false),
    ("stone", 0.6, true, false),
    ("bread", 1.6, false, true),
];

fn stack(game: &VoxelGame, key: &str) -> Result<Option<ItemStack>, String> {
    if key == "empty" {
        return Ok(None);
    }
    let id = game.items().id(key);
    id.map(|id| Some(ItemStack::new(id, 1)))
        .ok_or_else(|| format!("MW_HAND：没有物品 {key}"))
}

/// 按这一帧的镜头摆手。
pub fn place(
    hand: &mut Hand,
    gpu: &mut Renderer,
    game: &VoxelGame,
    frame: &Frame<'_>,
    key: &str,
    input: Input,
) -> Result<(), String> {
    let view = View {
        held: stack(game, key)?,
        items: game.items(),
        eye: frame.eye.as_vec3(),
        forward: frame.forward,
        up: frame.up,
        shown: true,
        input,
    };
    hand.update(gpu, game, view);
    Ok(())
}

/// 一张静态图里的手。
pub fn still(gpu: &mut Renderer, game: &VoxelGame, frame: &Frame<'_>) -> Result<(), String> {
    let Ok(key) = std::env::var("MW_HAND") else {
        return Ok(());
    };
    let input = Input {
        dt: 1.,
        ..Input::default()
    };
    place(&mut Hand::default(), gpu, game, frame, &key, input)
}

/// 按脚本逐帧画进 `dir`。`draw` 用当前的手画一张。
pub fn film(
    gpu: &mut Renderer,
    game: &VoxelGame,
    frame: &Frame<'_>,
    dir: &Path,
    mut draw: impl FnMut(&mut Renderer, &Path) -> Result<(), String>,
) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let mut hand = Hand::default();
    let mut index = 0;
    for (key, seconds, attack, eating) in SCRIPT {
        for _ in 0..(seconds * FPS).round() as u32 {
            let input = Input {
                attack,
                eating,
                dt: 1. / FPS,
                ..Input::default()
            };
            place(&mut hand, gpu, game, frame, key, input)?;
            draw(gpu, &dir.join(format!("{index:04}.png")))?;
            index += 1;
        }
    }
    Ok(())
}
