//! 最高档：会转的模型（掉落物、生物）转到不同角度时，侧面的亮度平缓变化。
//! 没有能离屏渲染的设备时自动跳过。
use glam::Vec3;
use mw_graphics::voxel::effects::Effects;
use mw_graphics::voxel::pack::ShaderPack;
use mw_graphics::voxel::textures::TileSet;
use mw_graphics::Renderer;
use mw_scene::scene::Frame;
use mw_scene::voxel::drops::{drop_meshes, DropInstance, DropShape};

const SIZE: [u32; 2] = [96, 64];

/// 镜头正前方一个转了 `degrees` 度的掉落方块，返回画面正中的颜色。
fn centre(r: &mut Renderer, degrees: f32) -> [u8; 3] {
    let drop = DropInstance {
        pos: [8., 10., 8.],
        yaw: degrees.to_radians(),
        copies: 1,
        block_light: 0,
        sky_light: 255,
        lift: 0.,
        shape: DropShape::Cube { tiles: [1; 6] },
    };
    let (v, device) = r.voxels().expect("区块");
    v.effects = Effects::ALL
        .without(Effects::BLOOM)
        .without(Effects::EXPOSURE);
    v.upload(device, &drop_meshes(&[drop], 1 + degrees as u64));
    r.time_of_day = 0.5;
    let frame = Frame {
        eye: Vec3::new(8., 10.125, 7.).into(),
        forward: Vec3::Z,
        up: Vec3::Y,
        seconds: 1.,
        landscape: &[],
        structures: &[],
        revision: 1,
        moving: &[],
        fov: 30.,
        far: 0.,
    };
    let ctx = egui::Context::default();
    let output = ctx.run_ui(Default::default(), |_| {});
    let path = std::env::temp_dir().join(format!("mw-turned-{}-{degrees}.png", std::process::id()));
    r.draw(&frame, &ctx, output, Some(&path)).expect("绘制");
    let file = std::io::BufReader::new(std::fs::File::open(&path).expect("截图"));
    let mut reader = png::Decoder::new(file).read_info().expect("截图");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).expect("截图");
    let _ = std::fs::remove_file(path);
    let at = ((SIZE[1] / 2 + 3) * SIZE[0] + SIZE[0] / 2 + 3) as usize;
    let step = info.color_type.samples();
    std::array::from_fn(|k| pixels[at * step + k])
}

#[test]
fn a_turning_drop_does_not_light_up_like_grass() {
    let Ok(mut r) = Renderer::offscreen(SIZE, false) else {
        return;
    };
    let pack = ShaderPack::builtin_top();
    r.enable_voxels(&TileSet::placeholder(4), &pack)
        .expect("着色器包");
    assert_eq!(r.voxels().expect("区块").0.tier(), pack.tier);
    let mut last = centre(&mut r, 0.);
    for degrees in [5., 6., 17., 18.5, 30.] {
        let now = centre(&mut r, degrees);
        let jump = (0..3).map(|k| now[k].abs_diff(last[k])).max().unwrap();
        assert!(jump < 24, "{degrees} 度：{last:?} 变成 {now:?}");
        last = now;
    }
}
