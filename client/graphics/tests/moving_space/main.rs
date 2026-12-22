//! 会动的格子：摆好之后的画面，必须和把同样的方块直接放在世界里一模一样。
//!
//! 参照画面由测试自己把顶点和法线转好，再当成静止区块上传，不经过摆放。
//! 需要一块显卡或软件光栅化驱动；没有时打印原因并跳过。
use glam::{DQuat, DVec3};
use mw_graphics::voxel::{effects::Effects, pack::Tier, ShadowPace};
use mw_graphics::{Quality, Renderer};
use mw_scene::voxel::Placement;
use std::f64::consts::FRAC_PI_2;

mod ring;
mod scene;
mod upkeep;
use scene::{cargo, load, open, place, settled, shoot, ID, TIERS};

/// 不同的像素数，和最大的通道差。
fn difference(a: &[u8], b: &[u8]) -> (usize, u8) {
    assert_eq!(a.len(), b.len());
    let gap = |(a, b): (&[u8], &[u8])| a.iter().zip(b).map(|(a, b)| a.abs_diff(*b)).max();
    let gaps = a.chunks(4).zip(b.chunks(4)).filter_map(gap);
    gaps.filter(|g| *g > 0)
        .fold((0, 0), |(n, most), g| (n + 1, most.max(g)))
}

/// 关掉自动曝光：边缘一个像素不同，会让整幅画面的亮度跟着差一丝。
fn steady(gpu: &mut Renderer) {
    let voxels = gpu.voxels().unwrap().0;
    voxels.effects = voxels.effects.without(Effects::EXPOSURE);
}

/// 转四分之一圈的倍数，外加整格平移。
fn quarters() -> Vec<Placement> {
    let turns = [
        DQuat::IDENTITY,
        DQuat::from_rotation_y(FRAC_PI_2),
        DQuat::from_rotation_z(FRAC_PI_2),
        DQuat::from_rotation_x(-FRAC_PI_2) * DQuat::from_rotation_y(2. * FRAC_PI_2),
    ];
    turns
        .into_iter()
        .map(|turn| Placement {
            at: DVec3::new(3., 21., -2.),
            turn,
        })
        .collect()
}

#[test]
fn a_placed_grid_looks_the_same_as_blocks_put_in_the_world() {
    for tier in TIERS {
        for (i, to) in quarters().into_iter().enumerate() {
            let Some(mut gpu) = open(tier, i == 1) else {
                return;
            };
            steady(&mut gpu);
            place(&mut gpu, to, false);
            load(&mut gpu);
            // 高档的云头一帧画得粗，都取第二帧。
            shoot(&mut gpu);
            let got = shoot(&mut gpu);
            gpu.voxels().unwrap().0.remove_space(ID);
            let empty = shoot(&mut gpu);
            let mut still = open(tier, i == 1).unwrap();
            steady(&mut still);
            let (voxels, device) = still.voxels().unwrap();
            voxels.upload(device, &settled(&cargo(), to));
            shoot(&mut still);
            let want = shoot(&mut still);
            let (seen, _) = difference(&empty, &want);
            assert!(seen > 3000, "参照画面里应当看得见这些方块：{seen}");
            let (n, most) = difference(&got, &want);
            // 四元数转出来的位置有末位舍入，面和阴影的边缘允许零星几个像素不同。
            assert!(
                n <= seen / 200,
                "{tier:?} 第 {i} 种摆放：{n} 个像素不同，最大 {most}"
            );
        }
    }
}

#[test]
fn turning_ends_up_where_a_fresh_renderer_would_draw_it() {
    let at = DVec3::new(3., 21., -2.);
    let pose = |angle: f64| Placement {
        at,
        turn: DQuat::from_rotation_z(angle),
    };
    for tier in [Tier::Low, Tier::High] {
        let Some(mut live) = open(tier, false) else {
            return;
        };
        load(&mut live);
        for i in 0..=30 {
            place(&mut live, pose(f64::from(i) * 0.02), false);
            shoot(&mut live);
        }
        // 远处的影子隔几帧才重画，停下后等它跟上。
        for _ in 0..4 {
            shoot(&mut live);
        }
        let mut fresh = open(tier, false).unwrap();
        load(&mut fresh);
        place(&mut fresh, pose(0.6), false);
        assert_eq!(shoot(&mut live), shoot(&mut fresh), "{tier:?}");

        // 去掉以后不留影子。
        live.voxels().unwrap().0.remove_space(ID);
        assert_eq!(shoot(&mut live), shoot(&mut open(tier, false).unwrap()));
    }
}

#[test]
fn shadows_are_redrawn_only_as_often_as_asked() {
    let Some(mut gpu) = open(Tier::High, false) else {
        return;
    };
    load(&mut gpu);
    let redraws = |gpu: &mut Renderer| gpu.voxels().unwrap().0.moving_shadow_redraws();
    let pose = |i: u32| Placement {
        at: DVec3::new(f64::from(i), 20., 0.),
        turn: DQuat::IDENTITY,
    };
    let pace = ShadowPace {
        every: [2, 5],
        texels: 0.5,
    };
    gpu.voxels().unwrap().0.set_shadow_pace(pace);
    place(&mut gpu, pose(0), false);
    // 静止世界的两张图头几帧错开画，先让它们都安定下来。
    (0..6).for_each(|_| drop(shoot(&mut gpu)));
    let before = redraws(&mut gpu);
    (0..10).for_each(|_| drop(shoot(&mut gpu)));
    assert_eq!(redraws(&mut gpu), before, "不动时不重画");
    for i in 1..=20 {
        place(&mut gpu, pose(i), false);
        shoot(&mut gpu);
    }
    // 二十帧里近处每两帧一次、远处每五帧一次；先前歇够了，第一帧都会画。
    assert_eq!(redraws(&mut gpu) - before, 10 + 4);
}

/// 开时域超分转动，最后一帧与停在同一处、历史攒满后的画面相差多少（平方和）。
fn smear(cut: bool) -> Option<f64> {
    let quality = Quality {
        temporal: true,
        sharpness: 0.,
        ..Quality::default()
    };
    let pose = |i: i32| Placement {
        at: DVec3::new(3., 21., -2.),
        turn: DQuat::from_rotation_y(f64::from(i) * 0.04),
    };
    let run = |poses: &mut dyn Iterator<Item = Placement>, cut| {
        let mut gpu = open(Tier::Baseline, false)?;
        gpu.set_quality(quality);
        load(&mut gpu);
        let mut last = Vec::new();
        for to in poses {
            place(&mut gpu, to, cut);
            last = shoot(&mut gpu);
        }
        gpu.upscaling().then_some(last)
    };
    let moving = run(&mut (0..=24).map(pose), cut)?;
    let still = run(&mut (0..=24).map(|_| pose(24)), false)?;
    let gaps = moving.iter().zip(&still);
    Some(gaps.map(|(a, b)| f64::from(a.abs_diff(*b)).powi(2)).sum())
}

#[test]
fn motion_of_the_grid_reaches_the_temporal_pass() {
    let (Some(told), Some(untold)) = (smear(false), smear(true)) else {
        return;
    };
    eprintln!("有运动信息 {told}，没有 {untold}");
    assert!(told < untold * 0.7, "有运动信息 {told}，没有 {untold}");
}
