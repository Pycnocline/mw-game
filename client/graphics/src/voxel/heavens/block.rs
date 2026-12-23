//! 着色器读的天光数据块。
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use mw_scene::voxel::daylight::Daylight;
use mw_scene::voxel::mist::Mist;
use mw_scene::voxel::sky::SkyState;

/// 日月看上去的角半径，弧度。比真实的大几倍，方块世界的视野里才像样。
const SUN_RADIUS: f32 = 0.013;
const MOON_RADIUS: f32 = 0.018;

/// 布局与 `shaders/top/daylight.wgsl` 的 `Daylight` 一致。
#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub(super) struct Block {
    sun: [f32; 4],
    sun_light: [f32; 4],
    moon: [f32; 4],
    moon_light: [f32; 4],
    main_light: [f32; 4],
    cloud: [f32; 4],
    night: [f32; 4],
    mist: [f32; 4],
    weather: [f32; 4],
    haze: [f32; 4],
    blush: [f32; 4],
    sky: [[f32; 4]; 9],
}

impl Block {
    pub fn new(day: &Daylight, sky: &SkyState) -> Self {
        let mist = Mist::of(sky);
        let with = |v: Vec3, w: f32| v.extend(w).to_array();
        let height = day.sun.body.dir.y;
        // 日落后天色慢慢暗透，星星才出来。
        let t = ((0.02 - height) / 0.2).clamp(0., 1.);
        let dark = t * t * (3. - 2. * t);
        let led_by_sun = f32::from(day.sun.body.dir.y >= day.moon.body.dir.y);
        Self {
            sun: with(day.sun.body.dir, SUN_RADIUS),
            sun_light: with(day.sun.body.light, led_by_sun),
            moon: with(day.moon.body.dir, MOON_RADIUS),
            moon_light: with(day.moon.body.light, dark),
            main_light: with(mist.gilded(day.main.light), day.strength()),
            cloud: with(day.cloud, day.overcast),
            night: with(Daylight::night(), 0.),
            mist: [mist.even, mist.low, mist.floor, mist.depth],
            weather: [sky.storm, sky.mood.heaps, sky.mood.veils, day.rich],
            haze: [
                mist.haze,
                mist.haze_depth,
                sky.mood.dust,
                f32::from(day.by_sun),
            ],
            blush: with(day.blush, sky.mood.moon),
            sky: day.sky.map(|c| with(c, 0.)),
        }
    }
}
