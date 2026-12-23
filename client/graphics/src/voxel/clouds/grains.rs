//! 云的图案每次取噪声的位置：转多少度、多少格重复一次、随风飘多快，全部列在这里，着色器只按编号取。
//!
//! 着色器拿到的是“相对渲染原点”的坐标，原点那一头和飘移在这里用双精度折成 0..1 的相位。
//! 离出生点多远、玩了多久，着色器里的数值都一样小；换原点时图案也不会跳。
use bytemuck::{Pod, Zeroable};
use wgpu::*;

/// 渲染原点的一个单位是多少格。
const UNIT: f64 = 4096.;
/// 云每秒往东、往南飘几格，与 `shaders/clouds.wgsl` 的 `cloud_drift` 一致。
const DRIFT: [f64; 2] = [1.6, 0.5];

/// 转角，写成余弦和正弦。
type Turn = [f64; 2];
const STRAIGHT: Turn = [1., 0.];
const LEFT: Turn = [0.8, 0.6];
const RIGHT: Turn = [0.6, -0.8];
const WIND: Turn = [0.94, 0.34];
/// 先转 `WIND` 再转 `LEFT`。
const WIND_LEFT: Turn = [
    WIND[0] * LEFT[0] - WIND[1] * LEFT[1],
    WIND[1] * LEFT[0] + WIND[0] * LEFT[1],
];

const COUNT: usize = 22;
/// 名字、转角、两个方向各多少格重复一次、飘的倍数。次序就是着色器里的编号。
const GRAINS: [(&str, Turn, [f64; 2], f64); COUNT] = [
    ("COVER_WIDE", LEFT, [2900.; 2], 1.),
    ("COVER_SMALL", STRAIGHT, [1150.; 2], 1.),
    ("BODY", STRAIGHT, [300.; 2], 1.),
    ("FLUFF", STRAIGHT, [85.; 2], 1.),
    ("MASS_WIDE", LEFT, [2700.; 2], 1.),
    ("MASS_SMALL", STRAIGHT, [980.; 2], 1.),
    ("MASS_EDGE", RIGHT, [370.; 2], 1.),
    ("HEAP", STRAIGHT, [310.; 2], 1.),
    ("PUFF", STRAIGHT, [118.; 2], 1.),
    ("CURL", STRAIGHT, [43.; 2], 1.),
    ("VEIL", STRAIGHT, [520.; 2], 1.),
    ("SLIT", STRAIGHT, [240.; 2], 1.),
    ("BEND", WIND, [9000.; 2], 3.),
    ("HAIR", WIND, [7000., 1500.], 3.),
    ("THREAD", WIND, [2600., 420.], 3.),
    ("FIELD", STRAIGHT, [7600.; 2], 1.7),
    ("TWIST", STRAIGHT, [2300.; 2], 1.7),
    // 鳞片云的三层。
    ("SCALE_BIG", WIND, [1500., 820.], 1.7),
    ("SCALE_BODY", WIND, [560., 270.], 1.7),
    ("SCALE_EDGE", WIND_LEFT, [210., 130.], 1.7),
    // 积云少的日子连成的长条。
    ("MASS_BAND", WIND, [5600., 1300.], 1.),
    // 云缝里更细的一层，光柱才分成一道道。
    ("SLIT_FINE", LEFT, [92.; 2], 1.),
];

/// 云从哪一刻飘起。画面的秒数每次进游戏都从零开始，只按它算，头顶永远是同一片云；
/// 进世界时对一次世界时钟，联机的人看到的也是同一片。之后只跟画面的秒数走，不受校时和睡觉影响。
#[derive(Default)]
pub struct Clock {
    /// 画面的零秒是世界的第几秒。
    zero: Option<f64>,
    due: Option<f64>,
}

impl Clock {
    /// 世界已经过了 `world` 秒。`fresh` 表示刚进世界，要重新对；否则只在还没对过时用。
    pub fn set(&mut self, world: f64, fresh: bool) {
        if fresh || self.zero.is_none() {
            self.due = Some(world);
        }
    }

    /// 画面的零秒是世界的第几秒；`local` 是画面现在的秒数。
    pub fn start(&mut self, local: f64) -> f64 {
        if let Some(world) = self.due.take() {
            self.zero = Some(world - local);
        }
        self.zero.unwrap_or(0.)
    }
}

/// 噪声坐标的一个分量：东、南两个方向的系数，和相位。
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Pod, Zeroable)]
struct Line([f32; 4]);

fn lines(origin: [i64; 2], seconds: f64) -> [[Line; 2]; COUNT] {
    let mut out = [[Line::default(); 2]; COUNT];
    for (slot, (_, [c, s], wide, speed)) in out.iter_mut().zip(&GRAINS) {
        let shift = [0, 1].map(|i| origin[i] as f64 * UNIT + DRIFT[i] * speed * seconds);
        *slot = [([*c, *s], wide[0]), ([-*s, *c], wide[1])].map(|(way, wide)| {
            let way = way.map(|v| v / wide);
            let phase = (way[0] * shift[0] + way[1] * shift[1]).rem_euclid(1.);
            Line([way[0] as f32, way[1] as f32, phase as f32, 0.])
        });
    }
    out
}

impl crate::voxel::VoxelRenderer {
    /// 每帧告诉渲染器世界已经过了多少秒，云从那一刻接着飘；`fresh` 表示刚进世界。见 [`Clock`]。
    pub fn set_cloud_clock(&mut self, world: f64, fresh: bool) {
        self.cloud_clock.set(world, fresh);
    }
}

pub(super) struct Grains(Buffer);

impl Grains {
    pub const BYTES: u64 = (COUNT * size_of::<[Line; 2]>()) as u64;

    pub fn new(device: &Device) -> Self {
        Self(device.create_buffer(&BufferDescriptor {
            label: Some("cloud grains"),
            size: Self::BYTES,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        }))
    }

    /// `origin` 是渲染原点，单位 4096 格。
    pub fn write(&self, queue: &Queue, origin: [i64; 2], seconds: f64) {
        queue.write_buffer(&self.0, 0, bytemuck::cast_slice(&lines(origin, seconds)));
    }

    pub fn binding(&self) -> BindingResource<'_> {
        self.0.as_entire_binding()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clouds_start_from_the_world_clock_and_never_jump() {
        let mut c = Clock::default();
        assert_eq!(c.start(5.), 0.);
        c.set(1000., false);
        assert_eq!(c.start(10.) + 10., 1000.);
        // 之后世界时钟被校过，云不跟着跳。
        c.set(5000., false);
        assert_eq!(c.start(20.) + 20., 1010.);
        // 进了另一个世界。
        c.set(300., true);
        assert_eq!(c.start(30.) + 30., 300.);
    }

    const SHADER: &str = include_str!("../shaders/clouds.wgsl");

    #[test]
    fn the_shader_uses_the_same_numbers() {
        for (i, (name, ..)) in GRAINS.iter().enumerate() {
            let line = format!("const GRAIN_{name} = {i};");
            assert!(SHADER.contains(&line), "着色器里少了 {line}");
        }
        assert!(SHADER.contains(&format!("array<Grain, {COUNT}>")));
        assert!(SHADER.contains("vec2(g.eye_time.w * 1.6, g.eye_time.w * 0.5)"));
    }

    /// 着色器那一步：`p` 是相对原点的坐标。
    fn at(line: Line, p: [f32; 2]) -> f32 {
        let [x, z, phase, _] = line.0;
        (x * p[0] + z * p[1] + phase).rem_euclid(1.)
    }

    /// 两个 0..1 的位置差多少，首尾相接。
    fn apart(a: f64, b: f64) -> f64 {
        let d = (a - b).rem_euclid(1.);
        d.min(1. - d)
    }

    /// 同一点，近处和远到一千亿格，都与直接用双精度算的一样。
    #[test]
    fn far_places_are_as_exact_as_the_origin() {
        let p = [1234.5f32, -987.25];
        for unit in [0, 1, -3, 12, 24_414_062, -24_414_062] {
            let origin = [unit, -unit];
            for (i, pair) in lines(origin, 40_000.).iter().enumerate() {
                let (name, [c, s], wide, speed) = &GRAINS[i];
                let w = [0, 1].map(|k| {
                    f64::from(p[k]) + origin[k] as f64 * UNIT + DRIFT[k] * speed * 40_000.
                });
                let want = [
                    (w[0] * c + w[1] * s) / wide[0],
                    (w[1] * c - w[0] * s) / wide[1],
                ];
                for k in 0..2 {
                    let off = apart(f64::from(at(pair[k], p)), want[k]);
                    assert!(off < 1e-4, "{name} 在 {unit} 处差 {off}");
                }
            }
        }
    }

    /// 走过换原点的边界，同一块云还在原处。
    #[test]
    fn moving_the_origin_does_not_move_the_clouds() {
        let old = lines([24, 0], 77.);
        let new = lines([25, -1], 77.);
        for (a, b) in old.iter().zip(&new) {
            for k in 0..2 {
                let before = at(a[k], [4090., -4000.]);
                let after = at(b[k], [4090. - 4096., -4000. + 4096.]);
                assert!(apart(before.into(), after.into()) < 1e-4);
            }
        }
    }
}
