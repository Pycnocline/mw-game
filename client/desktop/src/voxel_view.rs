//! 体素局的画面：材质包到纹理数组、准星目标的线框和裂纹、屏幕上的提示。

use glam::Vec3;
use mw_graphics::voxel::{pack::ShaderPack, pack_load, textures::TileSet};
use mw_graphics::Renderer;
use mw_play::FrameOutput;
use mw_scene::scene::{crack::crack, Cube};
use std::{env, path::PathBuf};

/// 材质包目录：`MW_PACK` 优先，否则从当前目录和程序所在目录向上找 `assets/packs/default`。
fn pack_dir() -> Option<PathBuf> {
    if let Some(dir) = env::var_os("MW_PACK") {
        return Some(PathBuf::from(dir));
    }
    [env::current_dir().ok(), env::current_exe().ok()]
        .into_iter()
        .flatten()
        .flat_map(|start| start.ancestors().map(PathBuf::from).collect::<Vec<_>>())
        .map(|dir| dir.join("assets/packs/default"))
        .find(|dir| dir.join("pack.json").is_file())
}

/// 给方块表里每个贴图槽一层材质。找不到材质包时用纯色占位，游戏照常可玩。
pub fn tiles(blocks: &[(String, [u16; 6])]) -> (TileSet, Vec<String>) {
    let loaded = pack_dir()
        .ok_or_else(|| "找不到材质包目录".to_string())
        .and_then(|dir| pack_load::load_dir(&dir));
    match loaded {
        Ok(pack) => pack_load::PackStack::new(vec![pack]).build_tiles(blocks, (0.6, 0.5)),
        Err(e) => {
            let count = blocks
                .iter()
                .flat_map(|b| b.1)
                .max()
                .map_or(1, |m| m as usize + 1);
            (
                TileSet::placeholder(count),
                vec![format!("材质包不可用，用占位色：{e}")],
            )
        }
    }
}

/// 打开体素渲染器。`shader_dir` 为空时用内置基础档。
pub fn enable(
    gpu: &mut Renderer,
    blocks: &[(String, [u16; 6])],
    high: bool,
) -> Result<Vec<String>, String> {
    let (set, mut log) = tiles(blocks);
    let tier = if high {
        mw_graphics::voxel::pack::Tier::High
    } else {
        mw_graphics::voxel::pack::Tier::Baseline
    };
    let pack = ShaderPack::load(None, tier);
    log.push(format!("着色器：{}", gpu.enable_voxels(&set, &pack)?));
    Ok(log)
}

/// 把一帧的网格交给渲染器。
pub fn upload(gpu: &mut Renderer, out: &mut FrameOutput) {
    if let Some((voxels, device)) = gpu.voxels() {
        for key in out.removed.drain(..) {
            voxels.remove(key);
        }
        voxels.upload(device, &out.meshes);
    }
}

/// 目标方块的细线框，加上挖掘进度的裂纹。
pub fn marks(out: &FrameOutput) -> Vec<Cube> {
    let mut cubes = Vec::new();
    let Some(hit) = out.target else {
        return cubes;
    };
    let cell = hit.cell.to_array();
    let base = Vec3::from(cell.map(|v| v as f32));
    const T: f32 = 0.012;
    for axis in 0..3 {
        for corner in 0..4 {
            let mut at = [0.5f32; 3];
            let (a, b) = ((axis + 1) % 3, (axis + 2) % 3);
            at[a] = if corner & 1 == 0 {
                -T / 2.
            } else {
                1. + T / 2.
            };
            at[b] = if corner & 2 == 0 {
                -T / 2.
            } else {
                1. + T / 2.
            };
            let mut size = [T; 3];
            size[axis] = 1. + T * 2.;
            cubes.push(Cube {
                center: (base + Vec3::from(at)).to_array(),
                size,
                color: 0x0b0f13,
                glow: 0.,
            });
        }
    }
    if let mw_player::MiningEvent::Progress { fraction, .. } = out.mining {
        crack(cell, fraction, &mut cubes);
    }
    cubes
}

/// 准星和手持方块名。
pub fn hud(ctx: &egui::Context, holding: &str, stats: &str) {
    egui::Area::new("voxel-hud".into())
        .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
        .interactable(false)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new("+")
                    .size(22.)
                    .color(egui::Color32::WHITE),
            );
        });
    egui::Area::new("voxel-info".into())
        .anchor(egui::Align2::LEFT_BOTTOM, egui::vec2(12., -12.))
        .interactable(false)
        .show(ctx, |ui| {
            ui.label(
                egui::RichText::new(format!("{holding}   {stats}")).color(egui::Color32::WHITE),
            );
        });
}
