//! 体素局的画面：材质包到纹理数组、准星目标的线框和裂纹、屏幕上的提示。

use mw_graphics::voxel::pack::{ShaderPack, Tier};
use mw_graphics::Renderer;
use mw_play::FrameOutput;
use mw_scene::scene::{crack::crack, outline, Cube};

/// 打开体素渲染器。`shader_dir` 为空时用内置基础档。
pub fn enable(
    gpu: &mut Renderer,
    blocks: &[(String, [u16; 6])],
    named: &[(u16, String)],
    high: bool,
) -> Result<Vec<String>, String> {
    let (set, mut log) = crate::voxel_pack::tiles(blocks, named);
    let pack = ShaderPack::load(None, tier(high));
    log.push(format!("着色器：{}", gpu.enable_voxels(&set, &pack)?));
    Ok(log)
}

fn tier(high: bool) -> Tier {
    if high {
        Tier::High
    } else {
        Tier::Baseline
    }
}

/// 游戏中换光影档位。失败时画面仍是原来那档。
pub fn set_shaders(gpu: &mut Renderer, high: bool) -> Result<(), String> {
    gpu.set_shader_pack(&ShaderPack::load(None, tier(high)))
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

/// 目标方块沿实际形状的细线框，加上挖掘进度的裂纹。
pub fn marks(out: &FrameOutput, game: &mw_play::VoxelGame) -> Vec<Cube> {
    let mut cubes = Vec::new();
    let Some(hit) = out.target else {
        return cubes;
    };
    let cell = hit.cell.to_array();
    let groups = game.outline_groups(cell);
    for boxes in &groups {
        outline::outline(cell, boxes, &mut cubes);
    }
    if let mw_player::MiningEvent::Progress { fraction, .. } = out.mining {
        let start = cubes.len();
        crack(cell, fraction, &mut cubes);
        outline::fit(&mut cubes[start..], cell, outline::bounds(&groups.concat()));
    }
    cubes
}

/// 停工机器头顶的小色块：红缺电、黄缺料、橙输出堵塞、紫等级不够、灰没配方、蓝开关停机。
#[cfg(feature = "factory")]
pub fn stall_cubes(stalls: &[(mw_world::BlockPos, mw_play::stall_marks::StallKind)]) -> Vec<Cube> {
    use mw_play::stall_marks::StallKind as K;
    stalls
        .iter()
        .map(|&(p, kind)| {
            let color = match kind {
                K::NoPower => 0xff4a3c,
                K::Missing => 0xffd23c,
                K::Blocked | K::PipeJam => 0xff8a1e,
                K::TierTooLow => 0xb46cff,
                K::Idle => 0x9aa4ad,
                K::Switched => 0x4aa8ff,
            };
            Cube {
                center: [p.x as f32 + 0.5, p.y as f32 + 1.3, p.z as f32 + 0.5],
                size: [0.18; 3],
                color,
                glow: 1.,
            }
        })
        .collect()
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
