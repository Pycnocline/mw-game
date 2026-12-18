//! 体素局的画面：材质包到纹理数组、准星目标的线框和裂纹、屏幕上的提示。

use glam::Vec3;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::Renderer;
use mw_play::FrameOutput;
use mw_scene::scene::{crack::crack, Cube};

/// 打开体素渲染器。`shader_dir` 为空时用内置基础档。
pub fn enable(
    gpu: &mut Renderer,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
    high: bool,
) -> Result<Vec<String>, String> {
    let (set, mut log) = crate::voxel_pack::tiles(blocks, named);
    let tier = if high {
        mw_graphics::voxel::pack::Tier::High
    } else {
        mw_graphics::voxel::pack::Tier::Baseline
    };
    let pack = ShaderPack::load(None, tier);
    log.push(format!("着色器：{}", gpu.enable_voxels(&set, &pack)?));
    Ok(log)
}

/// 雾跟着流式加载的视距走：远处的粗网格不会停在雾带里半透明地飘着，
/// 在加载边缘之前就已完全融进天空色。
pub fn fit_fog(gpu: &mut Renderer, radius_chunks: i32) {
    let reach = radius_chunks as f32 * 16.;
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.fog = [reach * 0.55, reach * 0.9];
    }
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

/// 世界里的掉落物：小方块，上下浮动，宽窄交替当作缓慢旋转；颜色由物品编号定。
pub fn loose_cubes(game: &mw_play::VoxelGame, seconds: f32) -> Vec<Cube> {
    game.loose_items()
        .map(|d| {
            let phase = seconds * 1.6 + d.id as f32 * 1.7;
            let turn = phase * 0.5;
            let hue = (d.item.wrapping_mul(2_654_435_761) >> 8) & 0xffffff;
            let size = if d.count > 1 { 0.3 } else { 0.24 };
            Cube {
                center: [
                    d.pos[0],
                    d.pos[1] + size / 2. + 0.06 + 0.05 * phase.sin(),
                    d.pos[2],
                ],
                size: [
                    size * (0.6 + 0.4 * turn.cos().abs()),
                    size,
                    size * (0.6 + 0.4 * turn.sin().abs()),
                ],
                color: 0x404040 + (hue & 0xbfbfbf),
                glow: 0.15,
            }
        })
        .collect()
}
