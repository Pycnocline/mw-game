//! 用小幅合成输入比对内置模型和离线重建结果。没有图形设备时跳过。
use super::Ai;
use crate::upscale::{bench::Bench, Upscaler};

const RENDER: [u32; 2] = [16, 9];
const DISPLAY: [u32; 2] = [32, 18];
const JITTER: [[f32; 2]; 4] = [
    [-0.375, 0.125],
    [0.125, -0.375],
    [0.375, 0.375],
    [-0.125, -0.125],
];

fn model(b: &Bench, display: [u32; 2], linear: bool) -> Ai {
    let s = &b.screen;
    let mut ai = Ai::new(&s.device, &s.queue, linear).expect("创建实验超分");
    ai.resize(&s.queue, RENDER, display);
    ai
}

// 第 3 到 15 帧相机连续移动，近景每帧向左半个绘制像素，天空没有运动。
// 色块的三个通道用不同周期，能检出候选色打包或卷积矩阵次序错误。
fn pattern(b: &mut Bench, ai: &mut Ai, frame: u32, reset: bool) {
    let t = frame.saturating_sub(2).min(13);
    b.moving = (3..=15).contains(&frame);
    b.drift(|x| if b.moving && x < 11 { 0.5 / 16. } else { 0. });
    b.paint_rgba(|x, y| {
        let r = 2 + (3 * x + 5 * y + t) % 11;
        let g = 3 + (x + 3 * y + 2 * t) % 10;
        let b = 1 + (7 * x + 2 * y + 3 * t) % 13;
        [r, g, b, 16].map(|v| v as f32 / 16.)
    });
    b.step(ai, JITTER[frame as usize % JITTER.len()], reset);
}

// 离线乙模型（校验和 3ac7935e）的 Reconstruction(length=12, sparse=True)。
// 输入同上，机位横坐标为 t，曝光为 1，矩阵末行为 (0,0,0,1)，反应遮罩全零。
// 依次为帧号、显示列、显示行、单精度三色。允许中间贴图与输出的半精度舍入。
const REFERENCE: &[(u32, usize, usize, [f32; 3])] = &[
    (0, 0, 0, [0.135733, 0.193129, 0.066652]),
    (0, 16, 8, [0.461191, 0.581134, 0.519902]),
    (2, 16, 8, [0.284864, 0.378704, 0.714396]),
    (2, 31, 17, [0.614891, 0.745212, 0.328745]),
    (3, 7, 5, [0.602679, 0.299183, 0.332558]),
    (3, 22, 13, [0.519796, 0.293636, 0.189226]),
    (11, 7, 5, [0.573158, 0.539189, 0.340156]),
    (11, 21, 12, [0.529458, 0.457748, 0.417372]),
    (15, 0, 0, [0.282388, 0.545121, 0.151514]),
    (15, 7, 5, [0.486284, 0.580043, 0.476468]),
    (15, 21, 12, [0.506581, 0.393474, 0.338598]),
    (15, 31, 17, [0.726888, 0.487513, 0.320081]),
    (16, 16, 8, [0.581302, 0.492557, 0.518895]),
    (16, 22, 13, [0.591844, 0.460991, 0.538202]),
    (17, 7, 5, [0.621069, 0.542673, 0.643643]),
    (17, 22, 13, [0.704977, 0.487599, 0.685181]),
];

#[test]
fn synthetic_sequence_matches_offline_across_motion_and_reset() {
    let Some(mut b) = Bench::new(RENDER, DISPLAY) else {
        return;
    };
    let builtin = std::env::var_os("MW_AI_WEIGHTS").is_none();
    let mut ai = model(&b, DISPLAY, false);
    b.relief(|x, _| if x < 11 { 4. } else { f32::INFINITY });
    let mut first = Vec::new();
    for frame in 0..18 {
        pattern(&mut b, &mut ai, frame, frame == 0);
        let pixels = b.read_rgba();
        for p in &pixels {
            assert!(p[..3].iter().all(|c| (0.0..=1.0).contains(c)));
            assert_eq!(p[3], 1.);
        }
        if builtin {
            for &(n, x, y, rgb) in REFERENCE {
                if n == frame {
                    let p = pixels[y * DISPLAY[0] as usize + x];
                    for (got, want) in p.into_iter().zip(rgb) {
                        assert!((got - want).abs() < 0.004, "帧 {n} ({x},{y}) {p:?} {rgb:?}");
                    }
                }
            }
        }
        if frame == 0 {
            first = pixels;
        }
    }
    // 相同输入在重置后应逐点回到首帧，不能读到环形缓冲或停步时的输出。
    pattern(&mut b, &mut ai, 0, true);
    assert_eq!(b.read_rgba(), first);
    pattern(&mut b, &mut ai, 3, false);
    ai.resize(&b.screen.queue, RENDER, DISPLAY);
    pattern(&mut b, &mut ai, 0, false);
    assert_eq!(b.read_rgba(), first);
}

#[test]
fn linear_color_survives_odd_height_and_camera_changes() {
    let display = [32, 17];
    let Some(b) = Bench::new(RENDER, display) else {
        return;
    };
    let mut b = b.linear();
    let mut ai = model(&b, display, true);
    let color = [0.125, 0.5, 2.0, 1.0];
    b.paint_rgba(|_, _| color);
    for (frame, jitter) in JITTER.into_iter().enumerate() {
        b.moving = matches!(frame, 1 | 2);
        b.shift(if b.moving { -0.5 } else { 0. });
        b.step(&mut ai, jitter, frame == 0);
        for pixel in b.read_rgba() {
            for (got, want) in pixel.into_iter().zip(color) {
                assert!((got - want).abs() < 0.01 * want, "帧 {frame} {pixel:?}");
            }
        }
    }
}
