//! macOS MetalFX 单元测试：验证历史采样位置、抖动符号、空域回退与后处理锐化。
use super::*;
use crate::upscale::bench::Bench;

#[test]
fn history_is_read_from_the_right_place_on_metalfx() {
    let Some(bench) = Bench::new([128; 2], [256; 2]) else {
        return;
    };
    if System::missing(&bench.screen.device).is_some() {
        return;
    }
    let mut upscaler = System::new(&bench.screen.device, false).expect("MetalFX");
    bench.check_history_place(&mut upscaler);
}

#[test]
fn scale_out_of_temporal_range_falls_back_to_spatial() {
    // 416 * 8 = 3328，满足 COPY_BYTES_PER_ROW_ALIGNMENT (256)；416 / 128 = 3.25x > 3.0x。
    let Some(bench) = Bench::new([128; 2], [416; 2]) else {
        return;
    };
    if System::missing(&bench.screen.device).is_some() {
        return;
    }
    let (min_s, max_s) = System::supported_scale_range(&bench.screen.device);
    assert!(
        min_s >= 1.0 && max_s >= min_s,
        "scale range {min_s}..={max_s}"
    );
    let mut upscaler = System::new(&bench.screen.device, false).expect("MetalFX");
    upscaler.resize(&bench.screen.queue, [128; 2], [416; 2]);
    assert!(
        upscaler.is_spatial(),
        "3.25x 超出时域上限 {max_s} 时应自动切换空域放大"
    );
    bench.paint(|x, _| if x < 64 { 0.2 } else { 0.8 });
    bench.step(&mut upscaler, [0.; 2], true);
    let red = bench.read();
    let left = red[208 * 416 + 80];
    let right = red[208 * 416 + 336];
    assert!(
        left < 0.35 && right > 0.65,
        "空域输出异常：left={left} right={right}"
    );
}

#[test]
fn spatial_scaler_works_for_sdr_and_hdr() {
    for linear in [false, true] {
        let Some(bench) = Bench::new([128; 2], [256; 2]) else {
            return;
        };
        if System::missing(&bench.screen.device).is_some() {
            return;
        }
        let mut upscaler =
            System::new_spatial(&bench.screen.device, [128; 2], [256; 2], linear).expect("空域");
        bench.paint(|x, y| if (x + y) % 2 == 0 { 0.25 } else { 0.75 });
        bench.step(&mut upscaler, [0.; 2], true);
        let red = bench.read();
        let mean: f32 = red.iter().sum::<f32>() / red.len() as f32;
        assert!(
            (mean - 0.5).abs() < 0.1,
            "linear={linear} 空域输出均值偏离：{mean}"
        );
    }
}

/// 实测验证抖动偏移符号：按 `view.rs` 规则（世界物体落在 `u_0 + jitter`）渲染亚像素竖边，
/// 对比 +jitter 与 -jitter 在 64.25（输出 x=128.5）和 64.0（输出 x=128.0）处的重建误差。
#[test]
fn jitter_sign_converges_subpixel_edge() {
    let Some(bench) = Bench::new([128; 2], [256; 2]) else {
        return;
    };
    if System::missing(&bench.screen.device).is_some() {
        return;
    }
    let phases = crate::view::phases(128, 256);
    let measure = |sign: f32, edge: f32| -> (f32, [f32; 6]) {
        let mut upscaler = System::new(&bench.screen.device, false).expect("MetalFX");
        upscaler.resize(&bench.screen.queue, [128; 2], [256; 2]);
        for i in 0..32u32 {
            let j = crate::view::jitter(i, phases);
            // 与 `view.rs` 一致：世界坐标 u_0 渲染在绘制像素 u_0 + j.x，
            // 因此绘制像素中心 (x + 0.5) 采样的世界位置是 (x + 0.5) - j.x。
            bench.paint(|x, _| {
                let world_u = (x as f32 + 0.5) - j.x;
                if world_u >= edge {
                    0.9
                } else {
                    0.1
                }
            });
            bench.step(&mut upscaler, [sign * j.x, sign * j.y], i == 0);
        }
        let red = bench.read();
        let row = 128 * 256;
        let mse: f32 = (120..136)
            .map(|x| {
                let truth = if (x as f32 + 0.5) >= edge * 2.0 {
                    0.9
                } else {
                    0.1
                };
                (red[row + x] - truth).powi(2)
            })
            .sum::<f32>()
            / 16.0;
        let sample = [
            red[row + 125],
            red[row + 126],
            red[row + 127],
            red[row + 128],
            red[row + 129],
            red[row + 130],
        ];
        (mse, sample)
    };
    for edge in [64.0, 64.25, 64.5] {
        let (mse_pos, s_pos) = measure(1.0, edge);
        let (mse_neg, s_neg) = measure(-1.0, edge);
        println!(
            "edge={edge} (out={}): +j MSE={mse_pos:.5} {s_pos:.3?} | -j MSE={mse_neg:.5} {s_neg:.3?}",
            edge * 2.0
        );
    }
    let (mse_pos, _) = measure(1.0, 64.5);
    let (mse_neg, _) = measure(-1.0, 64.5);
    assert!(
        mse_pos < mse_neg * 0.25 && mse_pos < 0.01,
        "+jitter 应显著优于 -jitter：+j={mse_pos} -j={mse_neg}"
    );
}

/// 实测验证 Y 轴抖动偏移符号（水平边界）。
#[test]
fn jitter_y_sign_converges_horizontal_edge() {
    let Some(bench) = Bench::new([128; 2], [256; 2]) else {
        return;
    };
    if System::missing(&bench.screen.device).is_some() {
        return;
    }
    let phases = crate::view::phases(128, 256);
    let measure = |sign: f32| -> f32 {
        let mut upscaler = System::new(&bench.screen.device, false).expect("MetalFX");
        upscaler.resize(&bench.screen.queue, [128; 2], [256; 2]);
        for i in 0..32u32 {
            let j = crate::view::jitter(i, phases);
            bench.paint(|_, y| {
                let world_v = (y as f32 + 0.5) - j.y;
                if world_v >= 64.5 {
                    0.9
                } else {
                    0.1
                }
            });
            bench.step(&mut upscaler, [sign * j.x, sign * j.y], i == 0);
        }
        let red = bench.read();
        (120..136)
            .map(|y| {
                let truth = if (y as f32 + 0.5) >= 129.0 { 0.9 } else { 0.1 };
                (red[y * 256 + 128] - truth).powi(2)
            })
            .sum::<f32>()
            / 16.0
    };
    let (mse_pos, mse_neg) = (measure(1.0), measure(-1.0));
    println!("horizontal edge=64.5: +j MSE={mse_pos:.5} | -j MSE={mse_neg:.5}");
    assert!(
        mse_pos < mse_neg * 0.25 && mse_pos < 0.01,
        "Y 轴 +jitter 应显著优于 -jitter：+j={mse_pos} -j={mse_neg}"
    );
}

#[test]
fn linear_hdr_without_exposure_uses_auto_exposure() {
    let Some(bench) = Bench::new([128; 2], [256; 2]) else {
        return;
    };
    if System::missing(&bench.screen.device).is_some() {
        return;
    }
    let mut upscaler = System::new(&bench.screen.device, true).expect("HDR MetalFX");
    upscaler.resize(&bench.screen.queue, [128; 2], [256; 2]);
    // 线性 HDR 高亮区域 > 1.0，不传 exposure 时应启用 autoExposureEnabled 并输出合理亮值。
    bench.paint(|x, _| if x < 64 { 0.25 } else { 2.5 });
    for i in 0..6 {
        bench.step(&mut upscaler, [0.; 2], i == 0);
    }
    let red = bench.read();
    let left = red[128 * 256 + 64];
    let right = red[128 * 256 + 192];
    assert!(
        left.is_finite() && right.is_finite() && left > 0.1 && left < 0.5 && right > 1.5,
        "HDR 自动曝光输出异常：left={left} right={right}"
    );
}
