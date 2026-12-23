//! 机位清单。加机位只改这里。

use super::scenery::Build;
use glam::Vec3;

pub(super) struct Station {
    pub key: &'static str,
    pub title: &'static str,
    /// 相对出生点落脚处。
    pub offset: Vec3,
    /// 度，0 朝北。
    pub yaw: f32,
    /// 弧度。
    pub pitch: f32,
    pub build: Option<Build>,
    /// 按 [`super::walk`] 的路线移动。
    pub walk: bool,
}

/// 现搭的平台离出生点多远、多高，免得碰到别的机位的视野。
const ASIDE: Vec3 = Vec3::new(200., 40., 0.);

/// 顺序就是报告里的顺序。偏航和俯仰的单位是度和弧度，偏移相对出生点落脚处。
pub(super) const ROUTE: [Station; 9] = [
    station(
        "surface_north",
        "地表向北",
        Vec3::new(0., 2., 0.),
        (0., -0.05),
        None,
    ),
    station(
        "surface_south",
        "地表向南",
        Vec3::new(0., 2., 0.),
        (180., -0.05),
        None,
    ),
    station(
        "aerial",
        "高空俯视",
        Vec3::new(0., 30., 0.),
        (45., -0.5),
        None,
    ),
    station(
        "underground",
        "地下小室",
        Vec3::new(0., -30., 0.),
        (0., 0.),
        Some(Build::Cave),
    ),
    station("pool", "水面", ASIDE, (30., -0.35), Some(Build::Pool)),
    station(
        "grove",
        "树林",
        Vec3::new(200., 40., 120.),
        (20., 0.1),
        Some(Build::Grove),
    ),
    station(
        "machines",
        "机器阵列",
        Vec3::new(200., 40., -200.),
        (8., -0.12),
        Some(Build::Machines),
    ),
    station(
        "glasshouse",
        "玻璃长廊",
        Vec3::new(200., 40., 240.),
        (0., 0.05),
        Some(Build::Glass),
    ),
    Station {
        walk: true,
        ..station(
            "walk",
            "移动路线",
            Vec3::new(0., 12., 0.),
            (0., -0.25),
            None,
        )
    },
];

const fn station(
    key: &'static str,
    title: &'static str,
    offset: Vec3,
    (yaw, pitch): (f32, f32),
    build: Option<Build>,
) -> Station {
    Station {
        key,
        title,
        offset,
        yaw,
        pitch,
        build,
        walk: false,
    }
}
