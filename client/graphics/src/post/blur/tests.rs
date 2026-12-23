//! 景深的数值核对：左右两块条纹放在不同距离，看各自清不清楚、边上有没有串色。
//! 没有能离屏渲染的设备时自动跳过。
use super::*;
use crate::device::Screen;
use crate::pipeline::DEPTH;
use crate::upscale::Method;

const SIDE: u32 = 512;
/// 左右两块的分界列。焦点在画面中间，落在右边那块上。
const EDGE: u32 = 200;
const FAR: f32 = 2048.;
/// 画出左红右绿的条纹，深度按两边的距离写。
const SCENE: &str = "
override left: f32; override right: f32; override edge: f32; override near: f32; override far: f32; override slip: f32;
@vertex fn vs(@builtin(vertex_index) k: u32) -> @builtin(position) vec4<f32> {
    return vec4(vec2(f32((k << 1u) & 2u), f32(k & 2u)) * 2. - 1., 0., 1.);
}
struct Out { @location(0) color: vec4<f32>, @builtin(frag_depth) depth: f32 }
@fragment fn fs(@builtin(position) p: vec4<f32>) -> Out {
    let first = p.x < edge;
    let behind = select(right, left, p.x < edge - slip);
    let v = f32(u32(p.x) / 4u % 2u) + 0.1;
    let z = far / (far - near) * (1. - near / behind);
    return Out(select(vec4(0., v, 0., 1.), vec4(v, 0., 0., 1.), first), z);
}";

/// 左右两块离镜头 `left`、`right` 格时，中间一行每个像素的红和绿。
/// 前一半是原图，后一半是虚化后的。
fn shoot(left: f32, right: f32) -> Option<[Vec<[f32; 2]>; 2]> {
    shoot_with(left, right, ([1., 1.], 0.), 0)
}

/// 同 [`shoot`]，另给焦点后面和前面各虚几倍、对焦最近按多少格算；深度的分界比颜色的靠左 `slip` 个像素。
fn shoot_with(
    left: f32,
    right: f32,
    (open, closest): ([f32; 2], f32),
    slip: u32,
) -> Option<[Vec<[f32; 2]>; 2]> {
    let size = [SIDE, SIDE];
    let s = Screen::open(None, size, false, Method::General).ok()?;
    let device = &s.device;
    let image = |format, usage| {
        let output = Output { format, samples: 1 };
        targets::texture(device, "test", size, output, usage)
    };
    let usage = TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_SRC;
    let views =
        [image(WIDE, usage), image(DEPTH, usage)].map(|t| t.create_view(&Default::default()));
    let module = device.create_shader_module(ShaderModuleDescriptor {
        label: None,
        source: ShaderSource::Wgsl(SCENE.into()),
    });
    let constants = [
        ("left", f64::from(left)),
        ("right", f64::from(right)),
        ("edge", f64::from(EDGE)),
        ("near", f64::from(NEAR)),
        ("far", f64::from(FAR)),
        ("slip", f64::from(slip)),
    ];
    let options = PipelineCompilationOptions {
        constants: &constants,
        ..Default::default()
    };
    let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: VertexState {
            module: &module,
            entry_point: Some("vs"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        primitive: Default::default(),
        depth_stencil: Some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: Some(true),
            depth_compare: Some(CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(FragmentState {
            module: &module,
            entry_point: Some("fs"),
            targets: &[Some(WIDE.into())],
            compilation_options: options,
        }),
        cache: None,
        multiview_mask: None,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    {
        let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                depth_slice: None,
                view: &views[0],
                resolve_target: None,
                ops: Default::default(),
            })],
            depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                view: &views[1],
                depth_ops: Some(Default::default()),
                stencil_ops: None,
            }),
            ..Default::default()
        });
        pass.set_pipeline(&pipeline);
        pass.draw(0..3, 0..1);
    }
    let shot = Shot {
        color: &views[0],
        depth: &views[1],
        far: FAR,
        open,
        closest,
        size,
        delta_ms: 16.,
    };
    let result = Blur::new(device, Detail::BEST).draw(device, &s.queue, &mut encoder, &shot);
    let row = u64::from(SIDE) * 8;
    let buffer = device.create_buffer(&BufferDescriptor {
        label: None,
        size: row * 2,
        usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    for (k, view) in [&views[0], &result].into_iter().enumerate() {
        let mut from = view.texture().as_image_copy();
        from.origin.y = SIDE / 2;
        let to = TexelCopyBufferInfo {
            buffer: &buffer,
            layout: TexelCopyBufferLayout {
                offset: row * k as u64,
                bytes_per_row: Some(row as u32),
                rows_per_image: None,
            },
        };
        let line = Extent3d {
            width: SIDE,
            ..Default::default()
        };
        encoder.copy_texture_to_buffer(from, to, line);
    }
    s.queue.submit([encoder.finish()]);
    buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
    device.poll(PollType::wait_indefinitely()).unwrap();
    let bytes = buffer.slice(..).get_mapped_range();
    let pixels: Vec<[f32; 2]> = bytemuck::cast_slice::<u8, u16>(&bytes)
        .chunks(4)
        .map(|p| [full(p[0]), full(p[1])])
        .collect();
    let (before, after) = pixels.split_at(SIDE as usize);
    Some([before.to_vec(), after.to_vec()])
}

/// 半精度浮点转单精度，不含无穷和非数。
fn full(v: u16) -> f32 {
    let (e, m) = (i32::from(v >> 10 & 31), f32::from(v & 1023) / 1024.);
    if e == 0 {
        m * 2f32.powi(-14)
    } else {
        (1. + m) * 2f32.powi(e - 15)
    }
}

/// 条纹的明暗差。
fn contrast(row: &[[f32; 2]], channel: usize) -> f32 {
    let values = row.iter().map(|p| p[channel]);
    values.clone().fold(0., f32::max) - values.fold(9., f32::min)
}

/// 整幅都在焦点上时，一个像素也不变。
#[test]
fn a_flat_wall_in_focus_is_untouched() {
    let Some([before, after]) = shoot(4., 4.) else {
        return;
    };
    for (a, b) in before.iter().zip(&after) {
        assert!((a[0] - b[0]).abs() < 2e-3 && (a[1] - b[1]).abs() < 2e-3);
    }
}

/// 近处的东西虚了，边缘会盖到身后的墙上；墙自己仍然清楚。
#[test]
fn a_near_thing_blurs_over_the_wall_behind_it() {
    let Some([before, after]) = shoot(1., 12.) else {
        return;
    };
    let edge = EDGE as usize;
    assert!(contrast(&after[40..120], 0) < 0.45 * contrast(&before[40..120], 0));
    assert!(contrast(&after[300..380], 1) > 0.98 * contrast(&before[300..380], 1));
    assert!(after[edge + 2][0] > 0.05, "{:?}", after[edge + 2]);
    assert!(after[edge + 24][0] < 1e-3);
}

/// 玩的时候看着远处，手边的东西也清楚。
#[test]
fn near_things_stay_sharp_while_playing() {
    let Some([before, after]) = shoot_with(1., FAR, ([1., 0.], 8.), 0) else {
        return;
    };
    for (a, b) in before.iter().zip(&after) {
        assert!((a[0] - b[0]).abs() < 2e-3 && (a[1] - b[1]).abs() < 2e-3);
    }
}

/// 玩的时候在屋里看着脚边的地面，对面的墙也清楚；拍照时照样虚掉。
#[test]
fn a_room_stays_sharp_while_looking_at_the_floor() {
    let Some([before, after]) = shoot_with(8., 1.5, ([1., 0.], 8.), 0) else {
        return;
    };
    for (a, b) in before.iter().zip(&after) {
        assert!((a[0] - b[0]).abs() < 2e-3 && (a[1] - b[1]).abs() < 2e-3);
    }
    let [before, after] = shoot(8., 1.5).expect("已经有设备");
    assert!(contrast(&after[40..120], 0) < 0.8 * contrast(&before[40..120], 0));
}

/// 颜色和深度错开一个像素时，虚掉的东西外面不留一条清楚的边。
#[test]
fn a_blurred_outline_leaves_no_thin_line() {
    let Some([before, after]) = shoot_with(1., 12., ([1., 1.], 0.), 1) else {
        return;
    };
    let edge = EDGE as usize;
    assert!(before[edge - 1][0] > 1.);
    let around = (after[edge - 3][0] + after[edge + 1][0]) / 2.;
    let line = after[edge - 1][0];
    assert!((line - around).abs() < 0.08, "{line} {around}");
}

/// 远处虚了，不会渗到焦点上的东西里。
#[test]
fn a_blurred_background_stays_behind_the_subject() {
    let Some([before, after]) = shoot(FAR, 1.5) else {
        return;
    };
    let edge = EDGE as usize;
    assert!(contrast(&after[40..120], 0) < 0.45 * contrast(&before[40..120], 0));
    for (a, b) in before[edge + 2..].iter().zip(&after[edge + 2..]) {
        assert!((a[0] - b[0]).abs() < 0.02 && (a[1] - b[1]).abs() < 0.02);
    }
}

/// 窗口再大，虚化层也不超过给定的行数，宽高比不变。
#[test]
fn the_soft_layer_is_capped() {
    let d = Detail::BEST;
    assert_eq!(d.size([1920, 1080]), [960, 540]);
    assert_eq!(d.size([3840, 2160]), [1280, 720]);
    assert_eq!(d.size([1, 1]), [1, 1]);
}
