//! 后处理的数值核对。没有能离屏渲染的设备时自动跳过。
use super::*;
use crate::device::Screen;
use crate::upscale::Method;

const SIZE: [u32; 2] = [64, 64];
const PLAIN: Look = Look {
    bloom: 0.,
    metering: false,
    film: false,
};

struct Bench {
    s: Screen,
    post: Post,
}

impl Bench {
    fn new() -> Option<Self> {
        let s = Screen::open(None, SIZE, false, Method::General).ok()?;
        let post = Post::new(&s.device, &s.queue, TextureFormat::Rgba8Unorm);
        Some(Self { s, post })
    }

    /// 处理一幅由 `pixel` 给出的灰度图，取回每个像素的红色通道。
    fn run(&mut self, look: Look, delta_ms: f32, pixel: impl Fn(u32, u32) -> f32) -> Vec<u8> {
        self.run_at(SIZE, look, delta_ms, pixel)
    }

    /// 同上，画面尺寸另给；宽度须是 64 的倍数。
    fn run_at(
        &mut self,
        size: [u32; 2],
        look: Look,
        delta_ms: f32,
        pixel: impl Fn(u32, u32) -> f32,
    ) -> Vec<u8> {
        let (device, queue) = (&self.s.device, &self.s.queue);
        let image = |format, usage| {
            let output = Output { format, samples: 1 };
            targets::texture(device, "test", size, output, usage)
        };
        let from = image(
            TextureFormat::Rgba16Float,
            TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        );
        let to = image(TextureFormat::Rgba8Unorm, TextureUsages::COPY_SRC);
        let data: Vec<u16> = (0..size[1])
            .flat_map(|y| (0..size[0]).map(move |x| (x, y)))
            .flat_map(|(x, y)| {
                let v = half(pixel(x, y));
                [v, v, v, half(1.)]
            })
            .collect();
        queue.write_texture(
            from.as_image_copy(),
            bytemuck::cast_slice(&data),
            TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(size[0] * 8),
                rows_per_image: None,
            },
            from.size(),
        );
        let buffer = device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(size[0] * size[1] * 4),
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = device.create_command_encoder(&Default::default());
        let views = [&from, &to].map(|t| t.create_view(&Default::default()));
        self.post.draw(
            device,
            queue,
            &mut encoder,
            (&views[0], &views[1]),
            size,
            look,
            delta_ms,
        );
        encoder.copy_texture_to_buffer(
            to.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(size[0] * 4),
                    rows_per_image: None,
                },
            },
            to.size(),
        );
        queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(MapMode::Read, |r| r.unwrap());
        device.poll(PollType::wait_indefinitely()).unwrap();
        let bytes = buffer.slice(..).get_mapped_range();
        bytes.chunks(4).map(|p| p[0]).collect()
    }
}

/// 正规范围内的半精度浮点，测试只用到这一段。
fn half(v: f32) -> u16 {
    if v < 6.2e-5 {
        return 0;
    }
    let bits = v.to_bits();
    (((bits >> 23) - 112) << 10 | (bits >> 13 & 0x3ff)) as u16
}

fn middle(image: &[u8]) -> u8 {
    image[(SIZE[1] / 2 * SIZE[0] + SIZE[0] / 2) as usize]
}

/// 色调映射正好抵消着色器里的 `untone`，关掉效果时画面不变。
#[test]
fn plain_look_restores_the_display_colour() {
    let Some(mut b) = Bench::new() else { return };
    for shown in [0f32, 0.1, 0.5, 0.9] {
        let linear = -(1. - shown * shown).ln() / 1.25;
        let got = middle(&b.run(PLAIN, 16., |_, _| linear));
        assert!(got.abs_diff((shown * 255.).round() as u8) <= 1, "{shown}");
    }
}

/// 只有高亮部分向外发光，普通亮度的白墙不会。
#[test]
fn only_highlights_glow() {
    let Some(mut b) = Bench::new() else { return };
    let glow = Look {
        bloom: 1.,
        metering: false,
        film: false,
    };
    let near = (32 * SIZE[0] + 40) as usize;
    let spot = |v: f32| {
        move |x: u32, y: u32| {
            let lit = (28..36).contains(&x) && (28..36).contains(&y);
            if lit {
                v
            } else {
                0.02
            }
        }
    };
    let dark = b.run(PLAIN, 16., spot(6.))[near];
    assert!(b.run(glow, 16., spot(6.))[near] > dark + 10);
    assert!(b.run(glow, 16., spot(0.7))[near] <= dark + 1);
}

/// 最高档的曲线：越亮越亮、不提前顶到白；中灰只压暗一点；暗部比高档的曲线压得更深。
#[test]
fn film_curve_has_a_toe_and_a_shoulder() {
    let Some(mut b) = Bench::new() else { return };
    let film = Look {
        film: true,
        ..PLAIN
    };
    let steps = [0.002, 0.01, 0.05, 0.18, 0.5, 1., 2., 4., 8.];
    let shown = steps.map(|v| middle(&b.run(film, 16., |_, _| v)));
    assert!(shown.windows(2).all(|w| w[0] < w[1]), "{shown:?}");
    // 0.18 落到 0.155，它的 2.2 次方根是 0.4285，乘 255 约 109。
    assert!(shown[3].abs_diff(109) <= 2, "{shown:?}");
    assert!(
        (200..230).contains(&shown[5]) && shown[7] < 252,
        "{shown:?}"
    );
    let plain = middle(&b.run(PLAIN, 16., |_, _| 0.002));
    assert!(shown[0] < plain, "{} {plain}", shown[0]);
}

/// 夜里亮度只有白天的百分之一，曝光要能拉回到看得清，但仍比白天暗。
#[test]
fn film_exposure_opens_up_at_night_but_keeps_it_night() {
    let Some(mut b) = Bench::new() else { return };
    let look = Look {
        metering: true,
        film: true,
        ..PLAIN
    };
    let [day, night] = [0.4, 0.004].map(|v| {
        b.post.reset();
        middle(&b.run(look, 16., |_, _| v))
    });
    assert!((95..150).contains(&day), "{day}");
    assert!(night > 25 && night < day - 40, "{night} {day}");
}

/// 暗处慢慢变亮，亮处慢慢压暗；第一帧和重置之后立刻到位。
#[test]
fn exposure_adapts_over_time() {
    let Some(mut b) = Bench::new() else { return };
    let look = Look {
        bloom: 0.,
        metering: true,
        film: false,
    };
    let day = middle(&b.run(look, 16., |_, _| 0.8));
    // 关掉测光也是慢慢回到 1，重置后才能直接比。
    b.post.reset();
    assert!(day < middle(&b.run(PLAIN, 16., |_, _| 0.8)));
    b.post.reset();
    b.run(look, 16., |_, _| 0.8);
    let first = middle(&b.run(look, 16., |_, _| 0.03));
    let mut last = first;
    for _ in 0..6 {
        let next = middle(&b.run(look, 1000., |_, _| 0.03));
        assert!(next >= last);
        last = next;
    }
    assert!(last > first + 5, "{first} -> {last}");
    b.post.reset();
    assert!(middle(&b.run(look, 16., |_, _| 0.03)).abs_diff(last) <= 1);
}

/// 叠加用的几级只看宽高比，大窗口前面多垫的级数每步不超过四分之一。
#[test]
fn glow_levels_keep_their_share_of_the_picture() {
    let full = level_sizes([1920, 1080]);
    assert_eq!(
        full,
        [[480, 270], [240, 135], [120, 67], [60, 33], [30, 16]]
    );
    for height in [360, 720, 1440, 2160, 4320] {
        let sizes = level_sizes([height * 16 / 9, height]);
        assert_eq!(sizes[sizes.len() - LEVELS..], full[..], "{height}");
        assert!(sizes[0][1] * 4 >= height, "{height}");
    }
}

/// 同一幅画面放大一倍，光晕散开的距离也放大一倍。
#[test]
fn glow_spreads_with_the_window() {
    let Some(mut b) = Bench::new() else { return };
    let look = Look {
        bloom: 1.,
        metering: false,
        film: false,
    };
    let mut row = |size: u32| {
        let lit = |v: u32| (size * 7 / 16..size * 9 / 16).contains(&v);
        let image = b.run_at([size; 2], look, 16., |x, y| {
            if lit(x) && lit(y) {
                6.
            } else {
                0.02
            }
        });
        // 从中心往右，每十六分之一画面取一点。
        [10, 11, 12, 13].map(|k| image[(size * size / 2 + size * k / 16) as usize])
    };
    let (small, large) = (row(512), row(1536));
    assert!(small[0] > small[3], "{small:?}");
    for (a, b) in small.iter().zip(large) {
        assert!(a.abs_diff(b) <= 6, "{small:?} {large:?}");
    }
}
