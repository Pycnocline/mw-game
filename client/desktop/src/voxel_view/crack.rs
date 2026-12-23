//! 挖掘裂纹叠加层的每帧更新，同时覆盖主世界与附着空间。

use mw_graphics::Renderer;
use mw_play::FrameOutput;
use mw_scene::scene::crack::crack_overlay_lit;

/// 把这一帧正在挖掘的方块裂纹交给渲染器（主世界与附着空间通用）。
pub fn set_crack(gpu: &mut Renderer, out: &FrameOutput, game: &mw_play::VoxelGame) {
    let pick = |p: [i32; 3]| {
        game.light_at(p.into())
            .map(|l| [l.block as f32 / 15., l.sky as f32 / 15.])
    };
    let face_light = |cell: [i32; 3], n: [i32; 3]| {
        let nbr = std::array::from_fn(|i| cell[i] + n[i]);
        match (pick(cell), pick(nbr)) {
            (Some(a), Some(b)) => [a[0].max(b[0]), a[1].max(b[1])],
            (a, b) => a.or(b).unwrap_or([0., 1.]),
        }
    };
    let overlay = if let Some(aim) = game.space_aim() {
        aim.crack.and_then(|fraction| {
            let mut ov = crack_overlay_lit(aim.cell, fraction, &aim.groups.concat(), |n| {
                let mid = std::array::from_fn(|i| aim.cell[i] as f32 + 0.5 + n[i] as f32);
                let world = aim.put(mid, [0.; 3]).0.floor().as_ivec3().to_array();
                face_light(world, [0; 3])
            })?;
            ov.transform_with(|p| {
                aim.put(p.map(|v| v as f32), [0.; 3])
                    .0
                    .to_array()
                    .map(f64::from)
            });
            Some(ov)
        })
    } else if let (Some(hit), mw_player::MiningEvent::Progress { fraction, .. }) =
        (out.target, out.mining)
    {
        let cell = hit.cell.to_array();
        let boxes = game.outline_groups(cell).concat();
        crack_overlay_lit(cell, fraction, &boxes, |n| face_light(cell, n))
    } else {
        None
    };
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_crack(overlay.as_ref());
    }
}

/// 清除当前帧的方块裂纹叠加层。
pub fn clear_crack(gpu: &mut Renderer) {
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.set_crack(None);
    }
}
