//! 画质设置只影响场景：界面保持原生分辨率，来回切换和改窗口尺寸都能出图。
//! 需要能离屏渲染的设备，没有时自动跳过。
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use mw_graphics::{Quality, Renderer};
use mw_scene::scene::{Cube, Frame};
use std::path::PathBuf;

const SIZE: [u32; 2] = [512, 320];

fn shot(r: &mut Renderer, name: &str) -> (Vec<u8>, usize) {
    let path: PathBuf = std::env::temp_dir().join(format!("mw-{}-{name}", std::process::id()));
    let ctx = egui::Context::default();
    ctx.set_fonts(egui::FontDefinitions::default());
    let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(512., 320.));
    let input = egui::RawInput {
        screen_rect: Some(screen),
        ..Default::default()
    };
    let output = ctx.run_ui(input, |ui| {
        let p = ui.ctx().layer_painter(egui::LayerId::background());
        let panel = egui::Rect::from_min_size(egui::pos2(20., 20.), egui::vec2(120., 40.));
        p.rect_filled(panel, 0., egui::Color32::BLACK);
        let font = egui::FontId::proportional(14.);
        let middle = egui::Align2::CENTER_CENTER;
        p.text(panel.center(), middle, "Aa 123", font, egui::Color32::WHITE);
    });
    let block = |x| Cube {
        center: [x, 0., -5.],
        size: [1.; 3],
        color: 0xe9954e,
        glow: 0.,
    };
    let frame = Frame {
        eye: glam::DVec3::ZERO,
        forward: glam::Vec3::NEG_Z,
        up: glam::Vec3::Y,
        seconds: 0.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[block(0.), block(2.)],
        fov: 60.,
        far: 200.,
    };
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("PNG");
    let mut data = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut data).expect("PNG");
    let _ = std::fs::remove_file(path);
    let width = info.width as usize;
    let channels = data.len() / width / info.height as usize;
    (data, width * channels)
}

#[test]
fn the_interface_stays_native_through_every_switch() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    let pack = ShaderPack::builtin();
    r.enable_voxels(&TileSet::placeholder(4), &pack)
        .expect("区块");
    let panel = |(data, stride): &(Vec<u8>, usize)| -> Vec<u8> {
        let channels = stride / SIZE[0] as usize;
        (20..60)
            .flat_map(|y| data[y * stride + 20 * channels..y * stride + 140 * channels].to_vec())
            .collect()
    };
    let native = shot(&mut r, "native.png");
    let want = panel(&native);
    assert!(want.iter().any(|v| *v > 200), "面板里有字");
    let quality = |scale, temporal| Quality {
        scale,
        temporal,
        sharpness: 0.5,
        ..Quality::default()
    };
    let steps = [
        (0.5, false),
        (0.5, true),
        (0.67, true),
        (1., true),
        (0.8, false),
        (0.5, true),
    ];
    for (scale, temporal) in steps {
        r.set_quality(quality(scale, temporal));
        for _ in 0..3 {
            let got = shot(&mut r, "scaled.png");
            assert_eq!(panel(&got), want, "{scale} {temporal}");
        }
        // 换窗口尺寸再换回来，历史贴图跟着重建。
        r.resize([700, 400]);
        shot(&mut r, "resized.png");
        r.resize(SIZE);
        // 重新载入区块渲染器后也要能接着用。
        r.enable_voxels(&TileSet::placeholder(4), &pack)
            .expect("区块");
    }
    r.set_quality(Quality::default());
    assert_eq!(shot(&mut r, "back.png"), native, "关掉后与原来逐字节相同");
}
