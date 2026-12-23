//! 自适应飞行与冲刺的规则。

use glam::Vec3;
use mw_coord::coord;
use mw_player::cruise::{Intent, Shape};
use mw_player::CellVec;
use mw_player::{
    Cruise, CruiseConfig, CruiseLimit, Drive, FrameInput, Medium, Player, PlayerConfig, VoxelView,
};

/// 只有 x = `wall` 处一面墙（`i32::MAX` 表示全空）。
struct Wall(i32);
impl VoxelView for Wall {
    fn medium(&self, c: CellVec) -> Medium {
        if c.x >= coord(self.0) {
            Medium::Solid
        } else {
            Medium::Air
        }
    }
}

const BODY: Shape = Shape {
    feet: glam::DVec3::ZERO,
    radius: 0.3,
    height: 1.8,
};
const BASE: f32 = 10.9;
const DT: f32 = 1.0 / 60.0;

fn run(world: &Wall, c: &mut Cruise, wish: Vec3, frames: u32) -> Drive {
    let cfg = CruiseConfig::default();
    let intent = Intent {
        wish,
        look: Vec3::X,
        base: BASE,
        sprint: false,
    };
    let mut out = Drive::default();
    for _ in 0..frames {
        out = c.plan(world, &cfg, BODY, intent, DT);
    }
    out
}

fn on() -> Cruise {
    let mut c = Cruise::default();
    c.enabled = true;
    c
}

#[test]
fn disabled_cruise_changes_nothing() {
    let mut c = Cruise::default();
    c.set_dash(true);
    assert_eq!(
        run(&Wall(i32::MAX), &mut c, Vec3::X, 120),
        Drive::Scale(1.0)
    );
}

#[test]
fn empty_sky_is_fast_and_near_blocks_is_normal_speed() {
    let mut c = on();
    run(&Wall(i32::MAX), &mut c, Vec3::X, 1);
    assert!(c.speed() < BASE * 1.1, "按下的瞬间不猛冲");
    run(&Wall(i32::MAX), &mut c, Vec3::X, 120);
    assert!((c.speed() - 100.0).abs() < 0.5, "{}", c.speed());
    // 墙在 3 格外：立刻回到普通速度。
    run(&Wall(3), &mut c, Vec3::X, 1);
    assert!((c.speed() - BASE).abs() < 0.01, "{}", c.speed());
    // 松开方向键后再按，从头加速。
    run(&Wall(i32::MAX), &mut c, Vec3::ZERO, 1);
    run(&Wall(i32::MAX), &mut c, Vec3::X, 1);
    assert!(c.speed() < BASE * 1.1);
}

#[test]
fn chosen_speed_is_flown_as_is_and_sprint_doubles_it() {
    let sky = Wall(i32::MAX);
    let mut c = on();
    c.set_speed(Some(5.0));
    assert_eq!(run(&sky, &mut c, Vec3::X, 1), Drive::Scale(5.0 / BASE));
    c.set_speed(Some(150.0));
    run(&sky, &mut c, Vec3::X, 1);
    assert_eq!((c.speed(), c.limit()), (150.0, None));
    let intent = Intent {
        wish: Vec3::X,
        look: Vec3::X,
        base: BASE * 2.0,
        sprint: true,
    };
    c.plan(&sky, &CruiseConfig::default(), BODY, intent, DT);
    assert_eq!(c.speed(), 200.0, "加倍后仍不超过硬上限");
    c.reset();
    assert_eq!(c.chosen(), Some(150.0));
}

#[test]
fn chosen_speed_still_slows_for_blocks_and_unready_picture() {
    let mut c = on();
    c.set_speed(Some(100.0));
    run(&Wall(8), &mut c, Vec3::X, 1);
    assert!(c.speed() < 30.0, "{}", c.speed());
    assert_eq!(c.limit(), Some(CruiseLimit::Obstacle));
    c.set_horizon(Some(48.0));
    run(&Wall(i32::MAX), &mut c, Vec3::X, 120);
    assert!((c.speed() - 40.0).abs() < 1.0, "{}", c.speed());
    assert_eq!(c.limit(), Some(CruiseLimit::Loading));
}

#[test]
fn dash_stops_short_of_a_wall() {
    let world = Wall(120);
    let mut c = on();
    c.set_dash(true);
    let cfg = CruiseConfig::default();
    let mut body = BODY;
    let mut top = 0.0f32;
    for _ in 0..600 {
        let intent = Intent {
            wish: Vec3::ZERO,
            look: Vec3::X,
            base: BASE,
            sprint: false,
        };
        let Drive::Dash(v) = c.plan(&world, &cfg, body, intent, DT) else {
            panic!("应在冲刺");
        };
        top = top.max(v.x);
        body.feet += (v * DT).as_dvec3();
    }
    assert!(top > 80.0, "{top}");
    let gap = 120.0 - (body.feet.x as f32 + body.radius);
    assert!((1.0..3.0).contains(&gap), "{gap}");
}

#[test]
fn unprepared_picture_ahead_slows_down_smoothly() {
    let mut c = on();
    run(&Wall(i32::MAX), &mut c, Vec3::X, 120);
    c.set_horizon(Some(48.0));
    run(&Wall(i32::MAX), &mut c, Vec3::X, 1);
    assert!(c.speed() > 80.0, "不是一下子刹住：{}", c.speed());
    run(&Wall(i32::MAX), &mut c, Vec3::X, 120);
    assert!((c.speed() - 40.0).abs() < 1.0, "{}", c.speed());
    c.set_horizon(None);
    run(&Wall(i32::MAX), &mut c, Vec3::X, 120);
    assert!((c.speed() - 100.0).abs() < 1.0, "{}", c.speed());
}

#[test]
fn dash_key_takes_off_only_when_flight_is_allowed() {
    let mut p = Player::new(Vec3::new(0.0, 5.0, 0.0), PlayerConfig::default());
    p.cruise.enabled = true;
    p.cruise.set_dash(true);
    p.update(&Wall(i32::MAX), &FrameInput::default(), DT);
    assert!(!p.body.flying);
    p.body.can_fly = true;
    let start = p.body.pos;
    for _ in 0..60 {
        p.update(&Wall(i32::MAX), &FrameInput::default(), DT);
    }
    // 默认朝 -Z 平视。
    assert!(
        p.body.flying && start.z - p.body.pos.z > 60.0,
        "{}",
        p.body.pos
    );
    p.cruise.set_dash(false);
    let at = p.body.pos;
    for _ in 0..30 {
        p.update(&Wall(i32::MAX), &FrameInput::default(), DT);
    }
    assert!((p.body.pos - at).length() < 15.0, "松开后很快停下");
}
