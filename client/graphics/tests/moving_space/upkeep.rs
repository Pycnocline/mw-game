//! 格子来去、昼夜更替和慢慢停下时，影子不出错。每一条都曾经出过错。
use super::difference;
use super::scene::{cargo, load, open, place, pool, settled, shoot, ID};
use glam::{DQuat, DVec3};
use mw_graphics::voxel::{pack::Tier, ShadowPace};
use mw_graphics::Renderer;
use mw_scene::voxel::parts::{PartFrame, PartInstance, PartRun};
use mw_scene::voxel::{sky::DayCycle, ChunkMesh, MeshPart, Placement};

fn at(x: f64, y: f64) -> Placement {
    Placement {
        at: DVec3::new(x, y, -2.),
        turn: DQuat::IDENTITY,
    }
}

fn frames(gpu: &mut Renderer, n: usize) {
    for _ in 0..n {
        shoot(gpu);
    }
}

#[test]
fn the_first_grid_does_not_darken_the_world() {
    let Some(mut gpu) = open(Tier::High, false) else {
        return;
    };
    let pace = ShadowPace {
        every: [6, 6],
        ..Default::default()
    };
    gpu.voxels().unwrap().0.set_shadow_pace(pace);
    frames(&mut gpu, 6);
    let before = shoot(&mut gpu);
    // 远在天上的空格子，什么也不画，只让阴影图换成混合的那张。
    place(&mut gpu, at(0., 300.), false);
    assert!(before == shoot(&mut gpu));
}

/// 顶点多到要独占一页缓冲。四边形都没有面积，不拖慢软件光栅化。
fn heavy(key: [i32; 3]) -> ChunkMesh {
    let mut one = MeshPart::default();
    let whole = &cargo()[0].opaque;
    one.vertices.extend([whole.vertices[0]; 4]);
    let mut mesh = ChunkMesh {
        key: key.map(i64::from),
        revision: 1,
        ..Default::default()
    };
    for quad in 0..270_000 {
        mesh.opaque.vertices.extend(&one.vertices);
        let indices = [0, 1, 2, 0, 2, 3].map(|i| quad * 4 + i);
        mesh.opaque.indices.extend(indices);
    }
    mesh
}

#[test]
fn blocks_can_go_away_at_night() {
    let Some(mut gpu) = open(Tier::High, false) else {
        return;
    };
    let day = DayCycle::new(0.45).state();
    let mut night = day;
    night.sun_dir = [0.3, -0.9, 0.1];
    let (voxels, device) = gpu.voxels().unwrap();
    voxels.sky_override = Some(day);
    voxels.upload_space(device, ID, &[heavy([0, 0, 0]), heavy([1, 0, 0])]);
    voxels.upload_space(device, ID, &cargo()[3..]);
    for i in 0..3 {
        place(&mut gpu, at(f64::from(i), 21.), false);
        shoot(&mut gpu);
    }
    let voxels = gpu.voxels().unwrap().0;
    voxels.sky_override = Some(night);
    voxels.remove_space_chunk(ID, [0, 0, 0]);
    voxels.remove_space_chunk(ID, [1, 0, 0]);
    shoot(&mut gpu);
}

#[test]
fn a_reused_number_does_not_keep_the_old_shadow() {
    let run = |reuse: bool| {
        let mut gpu = open(Tier::High, false)?;
        if reuse {
            load(&mut gpu);
            place(&mut gpu, at(3., 21.), false);
            frames(&mut gpu, 3);
            gpu.voxels().unwrap().0.remove_space(ID);
        }
        // 区块个数相同，但只有一个里面还有方块。
        let mut few = cargo();
        for mesh in &mut few[1..] {
            mesh.opaque = MeshPart::default();
            mesh.translucent = MeshPart::default();
        }
        let (voxels, device) = gpu.voxels().unwrap();
        voxels.upload_space(device, ID, &few);
        place(&mut gpu, at(3., 21.), true);
        frames(&mut gpu, 3);
        Some(shoot(&mut gpu))
    };
    assert!(run(true) == run(false));
}

#[test]
fn a_last_tiny_step_still_reaches_the_shadow() {
    let turned = |angle| Placement {
        turn: DQuat::from_rotation_z(angle),
        ..at(3., 21.)
    };
    let Some(mut live) = open(Tier::Low, false) else {
        return;
    };
    load(&mut live);
    place(&mut live, turned(0.6), false);
    frames(&mut live, 3);
    place(&mut live, turned(0.6007), false);
    frames(&mut live, 32);
    let mut fresh = open(Tier::Low, false).unwrap();
    load(&mut fresh);
    place(&mut fresh, turned(0.6007), false);
    assert!(shoot(&mut live) == shoot(&mut fresh));
}

/// 其他档的水面按格子坐标起伏，和直接放在世界里本来就差一点，不比。
/// 最高档的水面自成一个通道，会动的格子要另外绑定；世界里一滴水都没有时也得画出来。
#[test]
fn water_in_a_grid_looks_the_same_as_water_in_the_world() {
    let to = Placement {
        at: DVec3::new(3., 21., 12.),
        turn: DQuat::from_rotation_y(std::f64::consts::FRAC_PI_2),
    };
    let Some(mut gpu) = open(Tier::Top, false) else {
        return;
    };
    let (voxels, device) = gpu.voxels().unwrap();
    voxels.upload_space(device, ID, &pool());
    place(&mut gpu, to, false);
    shoot(&mut gpu);
    let got = shoot(&mut gpu);
    let mut still = open(Tier::Top, false).unwrap();
    let (voxels, device) = still.voxels().unwrap();
    voxels.upload(device, &settled(&pool(), to));
    shoot(&mut still);
    let want = shoot(&mut still);
    let mut dry = pool();
    dry[0].translucent = Default::default();
    let mut bare = open(Tier::Top, false).unwrap();
    let (voxels, device) = bare.voxels().unwrap();
    voxels.upload(device, &settled(&dry, to));
    shoot(&mut bare);
    let (wet, _) = difference(&shoot(&mut bare), &want);
    assert!(wet > 1000, "参照画面里应当看得见水：{wet}");
    let (n, most) = difference(&got, &want);
    assert!(n <= wet / 100, "{n} 个像素不同，最大 {most}");
}

fn put_part(gpu: &mut Renderer, x: Option<f32>) {
    let row = |axis: usize, at: f64| {
        std::array::from_fn(|i| {
            if i == 3 {
                at
            } else {
                f64::from(u8::from(i == axis))
            }
        })
    };
    let instances: Vec<_> = x
        .map(|x| PartInstance {
            rows: [row(0, x.into()), row(1, 18.), row(2, 10.)],
            light: [0, 255],
        })
        .into_iter()
        .collect();
    let count = instances.len() as u32;
    let run = PartRun {
        shape: 0,
        first: 0,
        hidden: 0,
        casts: count,
        count,
    };
    let frame = PartFrame {
        runs: vec![run; instances.len()],
        instances,
        order: 1,
    };
    let (voxels, device) = gpu.voxels().unwrap();
    voxels.set_parts(device, &frame);
}

/// 机器部件的影子画在静止那张上；格子停着不动时，部件动了、没了，影子也要跟上。
#[test]
fn a_parked_grid_does_not_freeze_the_shadows_of_machine_parts() {
    let ready = |tier, x| {
        let mut gpu = open(tier, false)?;
        let (voxels, device) = gpu.voxels().unwrap();
        voxels.set_part_shapes(device, &[cargo()[0].opaque.clone()]);
        load(&mut gpu);
        place(&mut gpu, at(-20., 20.), false);
        put_part(&mut gpu, x);
        (0..4).for_each(|_| drop(shoot(&mut gpu)));
        Some(gpu)
    };
    for tier in [Tier::Low, Tier::High, Tier::Top] {
        let Some(mut live) = ready(tier, Some(0.)) else {
            return;
        };
        for x in [Some(9.), None] {
            put_part(&mut live, x);
            shoot(&mut live);
            let got = shoot(&mut live);
            let want = shoot(&mut ready(tier, x).unwrap());
            assert_eq!(difference(&got, &want).0, 0, "{tier:?} 部件在 {x:?}");
        }
    }
}
