//! 自研超分：收敛到超采样、历史取对位置、该丢的旧画面要丢。没有显卡的机器上自动跳过。
use super::*;
use crate::upscale::bench::Bench;
use crate::view::jitter;

const SIZE: [u32; 2] = [128; 2];

fn own(b: &Bench, display: [u32; 2]) -> Own {
    let s = &b.screen;
    let mut own = Own::new(&s.device, &s.queue, false).expect("自研超分");
    own.resize(&s.queue, SIZE, display);
    own
}

#[test]
fn history_is_read_from_the_right_place() {
    let display = [256; 2];
    let Some(b) = Bench::new(SIZE, display) else {
        return;
    };
    b.check_history_place(&mut own(&b, display));
}

/// 竖直的黑白交界落在第 64 列里的三成处：静止攒够样本后，这一列该是七成亮度，左右仍是纯黑纯白。
#[test]
fn a_still_edge_converges_to_its_true_coverage() {
    let Some(b) = Bench::new(SIZE, SIZE) else {
        return;
    };
    let mut own = own(&b, SIZE);
    for frame in 0..64 {
        let shift = jitter(frame, 64).to_array();
        b.paint(|x, _| f32::from(x as f32 + 0.5 - shift[0] > 64.3));
        b.step(&mut own, shift, frame == 0);
    }
    let red = b.read();
    let row = &red[64 * 128..][..128];
    let light = row[64].powf(2.2);
    assert!((light - 0.7).abs() < 0.08, "交界处的亮度 {light}");
    assert!(row[62] < 0.05 && row[66] > 0.95, "两侧 {row:?}");
}

/// 镜头跳转时立刻丢掉旧画面；没有跳转而光变了，几帧内也要跟上。
#[test]
fn old_light_does_not_linger() {
    let Some(b) = Bench::new(SIZE, SIZE) else {
        return;
    };
    let middle = || b.read()[64 * 128 + 64];
    for (reset, frames) in [(true, 1), (false, 4)] {
        let mut own = own(&b, SIZE);
        b.paint(|_, _| 0.9);
        for frame in 0..20 {
            b.step(&mut own, [0.; 2], frame == 0);
        }
        assert!((middle() - 0.9).abs() < 0.02);
        b.paint(|_, _| 0.2);
        for _ in 0..frames {
            b.step(&mut own, [0.; 2], reset);
        }
        assert!((middle() - 0.2).abs() < 0.03, "{}", middle());
    }
}

/// 有纹理的表面上光变了：颜色还落在邻域范围里，要靠低频亮度看出来。
#[test]
fn a_textured_surface_follows_a_change_of_light() {
    let Some(b) = Bench::new(SIZE, SIZE) else {
        return;
    };
    let mut own = own(&b, SIZE);
    let grain = |x: u32, y: u32| ((x * 7 + y * 13) % 5) as f32 * 0.06 - 0.12;
    let mean = || {
        let red = b.read();
        (0..400)
            .map(|i| red[(40 + i / 20) * 128 + 40 + i % 20])
            .sum::<f32>()
            / 400.
    };
    let mut frame = 0;
    let mut run = |light: f32, frames: u32| {
        for _ in 0..frames {
            let shift = jitter(frame, 8).to_array();
            b.paint(|x, y| light + grain(x, y));
            b.step(&mut own, shift, frame == 0);
            frame += 1;
        }
    };
    run(0.5, 60);
    let before = mean();
    run(0.65, 10);
    let after = mean();
    assert!(after - before > 0.12, "只跟上了 {}", after - before);
}

/// 快速转头时整幅画面的运动不完全一样，半精度的运动贴图带着台阶；这不算表面错开。
#[test]
fn a_fast_turn_keeps_its_history() {
    let Some(b) = Bench::new([1024; 2], [1024; 2]) else {
        return;
    };
    let mut own = own(&b, SIZE);
    own.resize(&b.screen.queue, [1024; 2], [1024; 2]);
    b.drift(|x| 0.05 + 0.01 * (x as f32 / 1024.).powi(2));
    // 每行一明一暗，逐帧对调：历史还在就会互相抵消，丢了就跟着闪。
    let mut last = [0.; 2];
    for frame in 0..24 {
        b.paint(|_, y| if (y + frame) % 2 == 0 { 0.7 } else { 0.3 });
        b.step(&mut own, [0.; 2], frame == 0);
        if frame >= 22 {
            let red = b.read();
            last[frame as usize - 22] = (100..900).map(|x| red[512 * 1024 + x]).sum::<f32>() / 800.;
        }
    }
    let flicker = (last[0] - last[1]).abs();
    assert!(flicker < 0.06, "闪动 {flicker}");
}

/// 线性亮度下移动时，灯不会越积越亮，灯旁的暗处也不会被减成黑边。
#[test]
fn a_bright_lamp_neither_grows_nor_darkens_its_surroundings() {
    let Some(b) = Bench::new(SIZE, SIZE).map(Bench::linear) else {
        return;
    };
    let s = &b.screen;
    let mut own = Own::new(&s.device, &s.queue, true).expect("自研超分");
    own.resize(&s.queue, SIZE, SIZE);
    b.shift(0.5);
    for frame in 0..30 {
        // 灯随画面每帧左移半个像素，每帧给出它压住各列的真实比例。
        let left = 80. - frame as f32 * 0.5;
        b.paint(|x, _| {
            let cover = (x as f32 + 1. - left).clamp(0., 1.) - (x as f32 - left - 6.).clamp(0., 1.);
            0.2 + 29.8 * cover
        });
        b.step(&mut own, [0.; 2], frame == 0);
    }
    let red = b.read();
    let row = &red[64 * 128..][..128];
    let most = row.iter().fold(0_f32, |a, v| a.max(*v));
    let least = row[8..120].iter().fold(9_f32, |a, v| a.min(*v));
    assert!((20. ..40.).contains(&most), "最亮 {most}");
    assert!(least > 0.12, "最暗 {least}");
}

#[test]
fn every_modern_backend_is_supported() {
    for backend in [Backend::Vulkan, Backend::Dx12, Backend::Metal] {
        assert_eq!(Own::missing(backend), None);
    }
    assert!(Own::missing(Backend::Gl).is_some());
}

/// 交给插帧的上一帧深度须是前一次录制写下的那张；丢掉历史的那一帧什么也不给。
#[test]
fn guides_pair_this_frame_with_the_one_before() {
    let Some(b) = Bench::new(SIZE, SIZE) else {
        return;
    };
    let mut own = own(&b, SIZE);
    assert!(own.guides().is_none());
    b.step(&mut own, [0.; 2], false);
    assert!(own.guides().is_none(), "第一帧没有上一帧");
    for _ in 0..3 {
        let written = own.images.past[own.turn].depth.clone();
        b.step(&mut own, [0.; 2], false);
        let g = own.guides().expect("连续的帧");
        assert!(*g.past != written, "本帧刚写的那张不能当上一帧");
        b.step(&mut own, [0.; 2], false);
        let g = own.guides().expect("连续的帧");
        assert_eq!(g.render, SIZE);
        assert!(*g.past == written, "该给前一次录制写下的那张");
    }
    b.step(&mut own, [0.; 2], true);
    assert!(own.guides().is_none(), "传送");
}
