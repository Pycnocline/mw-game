//! 弯在大环上的面：法线按位置算出来，明暗应当和直接写明朝向的面一样。
use super::difference;
use super::scene::{open, place, shoot, slab, ID, TIERS};
use glam::{DQuat, DVec3};
use mw_scene::voxel::vertex::RING_FIRST;
use mw_scene::voxel::{ChunkMesh, Placement, RingBend};

/// 环上转过四分之一圈处的一小块，内甲板在那里朝 -x。
fn patch(ring: bool) -> ChunkMesh {
    let mut m = ChunkMesh {
        key: [4, 0, 0],
        revision: 1,
        ..Default::default()
    };
    slab(&mut m.opaque, [6., 0., 0.], [11., 2., 6.], 1);
    if ring {
        // 朝 +x、-x、+y、-y、+z、-z 的面，依次是地面反面、地面、沿环正反、绕截面正反。
        let codes = [3, 2, 0, 1, 4, 5].map(|c| RING_FIRST + c);
        let all = m.opaque.vertices.iter_mut();
        all.for_each(|v| v.normal = codes[usize::from(v.normal)]);
    }
    m
}

#[test]
fn ring_faces_are_shaded_by_where_they_are() {
    let turns = [
        DQuat::IDENTITY,
        DQuat::from_rotation_z(2.),
        DQuat::from_rotation_y(-0.7) * DQuat::from_rotation_z(-1.),
    ];
    for tier in TIERS {
        for turn in turns {
            let look = |ring: bool| {
                let mut gpu = open(tier, false)?;
                let at = DVec3::new(0., 14., 0.) - turn * DVec3::new(72., 1., 3.);
                let (v, device) = gpu.voxels().unwrap();
                v.upload_space(device, ID, &[patch(ring)]);
                // 半径取大一点，这一块都落在内甲板上。
                let bend = RingBend {
                    radius: 80.,
                    deck_half: 10.,
                    lofty: true,
                };
                v.bend_space(device, ID, bend);
                place(&mut gpu, Placement { at, turn }, false);
                shoot(&mut gpu);
                Some(shoot(&mut gpu))
            };
            let (Some(got), Some(want)) = (look(true), look(false)) else {
                return;
            };
            // 这一块跨着一度半，明暗允许差一点，朝向错了会差几十。
            let (_, most) = difference(&got, &want);
            assert!(most <= 10, "{tier:?} {turn}: {most}");
        }
    }
}
