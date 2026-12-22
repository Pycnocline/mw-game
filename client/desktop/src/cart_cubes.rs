//! 厂房里搬运车的样子：沿顶棚走的小车，两根吊杆，下面挂一箱颜色随货变的料。

use mw_play::CartMark;
use mw_scene::scene::Cube;

/// 车架、吊杆和指示灯的颜色。
const FRAME: u32 = 0x3a4048;
const HANGER: u32 = 0x9aa4ad;
const LAMP: u32 = 0x5fe0ff;

/// 每辆车画五块。
pub fn cart_cubes(carts: &[CartMark]) -> Vec<Cube> {
    carts.iter().flat_map(cart).collect()
}

fn cart(mark: &CartMark) -> [Cube; 5] {
    let at = mark.position();
    let part = |off: [f32; 3], size, color, glow| Cube {
        center: [0, 1, 2].map(|i| at[i] + off[i]),
        size,
        color,
        glow,
    };
    // 装得越满箱子越高。
    let tall = 0.2 + 0.3 * mark.count.min(16) as f32 / 16.;
    [
        part([0., 0.38, 0.], [0.7, 0.16, 0.7], FRAME, 0.),
        part([0., 0.48, 0.], [0.24, 0.05, 0.24], LAMP, 1.),
        part([-0.24, 0.16, 0.], [0.05, 0.3, 0.05], HANGER, 0.),
        part([0.24, 0.16, 0.], [0.05, 0.3, 0.05], HANGER, 0.),
        part(
            [0., 0.02 - tall / 2., 0.],
            [0.56, tall, 0.56],
            mark.color,
            0.,
        ),
    ]
}
