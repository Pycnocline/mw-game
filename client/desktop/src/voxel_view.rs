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

/// 把环境快照转换为天空与日光参数交给体素渲染器。
pub fn set_environment(gpu: &mut Renderer, env: &mw_world::environment::EnvironmentView) {
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.sky_override = Some(mw_scene::voxel::sky::SkyState::from_environment(env));
    }
}

/// 世界里的掉落物交给渲染器：方块用真实贴图的小方块，其他物品是图标做的薄片。
/// 每帧调用，没有掉落物时清空上一帧的。
/// 生物也走同一条动态网格通道，画成简单的盒子模型。
pub fn set_drops(
    gpu: &mut Renderer,
    game: &mw_play::VoxelGame,
    actors: &[mw_scene::voxel::actors::ActorRenderInstance],
) {
    use mw_scene::voxel::{actor_mesh, drops};
    let revision = next_revision();
    let meshes = actor_mesh::merge_dynamic(
        drops::drop_meshes(&game.drop_instances(), revision),
        actor_mesh::actor_meshes(&game.actor_draws(actors), revision),
    );
    if let Some((voxels, device)) = gpu.voxels() {
        voxels.set_dynamic(device, &meshes);
    }
}

/// 掉落物网格的版本号，每次调用加一，渲染器据此知道要不要重传。
fn next_revision() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};
    static REVISION: AtomicU64 = AtomicU64::new(1);
    REVISION.fetch_add(1, Ordering::Relaxed)
}
