//! 厂房里运货的样子：沿顶棚走的小车挂一箱料，地面机器人驮一箱料；箱子颜色随货变。

use mw_play::CartMark;
use mw_scene::scene::Cube;

/// 车架、吊杆、指示灯和机器人外壳的颜色。
const FRAME: u32 = 0x3a4048;
const HANGER: u32 = 0x9aa4ad;
const LAMP: u32 = 0x5fe0ff;
const SHELL: u32 = 0xe8a13a;
/// 机器人靠右走，对开时错得开。
const LANE: f32 = 0.24;

/// 每辆车、每台机器人都画五块。
pub fn cart_cubes(carts: &[CartMark]) -> Vec<Cube> {
    let draw = |mark: &CartMark| match mark.heading() {
        Some(ahead) => robot(mark, ahead.map(|v| v as f32)),
        None => cart(mark),
    };
    carts.iter().flat_map(draw).collect()
}

/// 以 `at` 为原点摆一块。
fn part(at: [f32; 3], off: [f32; 3], size: [f32; 3], color: u32, glow: f32) -> Cube {
    Cube {
        center: [0, 1, 2].map(|i| f64::from(at[i] + off[i])),
        size,
        color,
        glow,
    }
}

/// 装得越满箱子越高。
fn load(mark: &CartMark) -> f32 {
    0.2 + 0.3 * mark.count.min(16) as f32 / 16.
}

fn cart(mark: &CartMark) -> [Cube; 5] {
    let at = mark.position();
    let tall = load(mark);
    let hanger = |x| part(at, [x, 0.16, 0.], [0.05, 0.3, 0.05], HANGER, 0.);
    let low = 0.02 - tall / 2.;
    [
        part(at, [0., 0.38, 0.], [0.7, 0.16, 0.7], FRAME, 0.),
        part(at, [0., 0.48, 0.], [0.24, 0.05, 0.24], LAMP, 1.),
        hanger(-0.24),
        hanger(0.24),
        part(at, [0., low, 0.], [0.56, tall, 0.56], mark.color, 0.),
    ]
}

/// 贴地的底盘、橙色车身、车头灯条、背后的立杆，背上一箱料。`ahead` 是朝向。
fn robot(mark: &CartMark, [dx, dz]: [f32; 2]) -> [Cube; 5] {
    let mut at = mark.position();
    at[0] -= dz * LANE;
    at[2] += dx * LANE;
    // 沿车身长、宽两个方向的尺寸换成 X、Z。
    let size = |long: f32, tall, wide: f32| {
        let (x, z) = (dx.abs(), dz.abs());
        [long * x + wide * z, tall, wide * x + long * z]
    };
    let on = |along: f32, y| [dx * along, y, dz * along];
    let tall = load(mark);
    [
        part(at, [0., -0.42, 0.], size(0.8, 0.12, 0.6), FRAME, 0.),
        part(at, [0., -0.27, 0.], size(0.94, 0.18, 0.68), SHELL, 0.),
        part(at, on(0.48, -0.25), size(0.03, 0.06, 0.5), LAMP, 1.),
        part(at, on(-0.42, 0.1), size(0.06, 0.6, 0.5), HANGER, 0.),
        part(
            at,
            on(0.06, tall / 2. - 0.18),
            size(0.72, tall, 0.56),
            mark.color,
            0.,
        ),
    ]
}
