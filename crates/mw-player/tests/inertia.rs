use glam::{IVec3, Vec2, Vec3};
use mw_player::{Body, Medium, MoveInput, PlayerConfig, Surface, VoxelView};

const DT: f32 = 1.0 / 120.0;

/// 一整片指定地面，y<0 是实心；`water` 时上面全是向 +X 流的水。
struct Field {
    ground: Surface,
    water: bool,
}

impl VoxelView for Field {
    fn medium(&self, c: IVec3) -> Medium {
        match c.y {
            y if y < 0 => Medium::Solid,
            _ if self.water => Medium::Liquid,
            _ => Medium::Air,
        }
    }

    fn surface(&self, _: IVec3) -> Surface {
        self.ground
    }

    fn current(&self, _: IVec3) -> Vec2 {
        Vec2::new(1.2, 0.0)
    }
}

fn dry(ground: Surface) -> Field {
    Field {
        ground,
        water: false,
    }
}

fn run(b: &mut Body, w: &Field, i: MoveInput, secs: f32) {
    let c = PlayerConfig::default();
    for _ in 0..(secs / DT).round() as u32 {
        b.step(w, &c, 0.0, &i, DT);
    }
}

fn body(y: f32) -> Body {
    Body::new(Vec3::new(0.5, y, 0.5), &PlayerConfig::default())
}

fn forward(sprint: bool) -> MoveInput {
    MoveInput {
        forward: 1.0,
        sprint,
        ..Default::default()
    }
}

/// 走满速后松手滑出多远。
fn slide(ground: Surface) -> f32 {
    let w = dry(ground);
    let mut b = body(0.0);
    run(&mut b, &w, forward(false), 3.0);
    let from = b.pos;
    run(&mut b, &w, MoveInput::default(), 6.0);
    b.pos.distance(from)
}

#[test]
fn ground_decides_how_far_you_slide() {
    let plain = slide(Surface::Plain);
    assert!((0.25..0.6).contains(&plain), "{plain}");
    assert!(slide(Surface::Ice) > plain * 5.0);
    assert!(slide(Surface::Sand) < plain);
    assert!(slide(Surface::Mud) < slide(Surface::Sand));
}

#[test]
fn sneaking_stops_almost_on_the_spot() {
    let w = dry(Surface::Plain);
    let mut b = body(0.0);
    let creep = MoveInput {
        sneak: true,
        ..forward(false)
    };
    run(&mut b, &w, creep, 1.0);
    let from = b.pos;
    let hold = MoveInput {
        sneak: true,
        ..Default::default()
    };
    run(&mut b, &w, hold, 1.0);
    assert!(b.pos.distance(from) < 0.05);
}

#[test]
fn a_jump_keeps_its_take_off_speed() {
    let w = dry(Surface::Plain);
    let mut b = body(0.0);
    run(&mut b, &w, forward(true), 1.0);
    let take_off = b.vel.z;
    let jump = MoveInput {
        jump: true,
        ..Default::default()
    };
    b.step(&w, &PlayerConfig::default(), 0.0, &jump, DT);
    run(&mut b, &w, MoveInput::default(), 0.4);
    assert!(!b.on_ground);
    assert!(b.vel.z / take_off > 0.85, "{} -> {}", take_off, b.vel.z);
}

#[test]
fn an_outside_shove_wears_off_instead_of_vanishing() {
    let w = dry(Surface::Plain);
    let mut b = body(0.0);
    run(&mut b, &w, MoveInput::default(), 0.1);
    b.vel.x = 8.0;
    run(&mut b, &w, MoveInput::default(), 0.1);
    assert!(b.vel.x > 4.0, "{}", b.vel.x);
    run(&mut b, &w, MoveInput::default(), 1.0);
    assert!(b.vel.x.abs() < 1e-3 && b.pos.x > 1.5);
}

#[test]
fn flowing_water_carries_a_resting_body() {
    let w = Field {
        ground: Surface::Plain,
        water: true,
    };
    let mut b = body(0.0);
    run(&mut b, &w, MoveInput::default(), 1.0);
    assert!((b.vel.x - 1.2).abs() < 0.05 && b.pos.x > 1.0, "{}", b.vel.x);
}
