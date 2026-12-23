use glam::{Vec2, Vec3};
use mw_player::CellVec;
use mw_player::{Body, Medium, MoveInput, PlayerConfig, Surface, VoxelView};

const DT: f32 = 1.0 / 120.0;

/// 一整片指定地面，y<0 是实心；`water` 时上面全是向 +X 流的水。
struct Field {
    ground: Surface,
    water: bool,
}

impl VoxelView for Field {
    fn medium(&self, c: CellVec) -> Medium {
        match c.y {
            y if y < 0 => Medium::Solid,
            _ if self.water => Medium::Liquid,
            _ => Medium::Air,
        }
    }

    fn surface(&self, _: CellVec) -> Surface {
        self.ground
    }

    fn current(&self, _: CellVec) -> Vec2 {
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
    b.pos.distance(from) as f32
}

#[test]
fn ground_decides_how_far_you_slide() {
    let plain = slide(Surface::Plain);
    assert!((0.25..0.6).contains(&plain), "{plain}");
    assert!(slide(Surface::Ice) > plain * 5.0);
    assert!(slide(Surface::Sand) < plain);
    assert!(slide(Surface::Mud) < slide(Surface::Sand));
}

/// 站定后按住前进，多少秒到目标速度的 95%。
fn start_time(ground: Surface, sprint: bool) -> f32 {
    let (w, c) = (dry(ground), PlayerConfig::default());
    let mut b = body(0.0);
    run(&mut b, &w, MoveInput::default(), 0.5);
    let target = if sprint { c.sprint_speed } else { c.walk_speed };
    let mut t = 0.0;
    while b.vel.length() < 0.95 * target && t < 5.0 {
        b.step(&w, &c, 0.0, &forward(sprint), DT);
        t += DT;
    }
    t
}

#[test]
fn starting_to_move_is_snappy_except_on_ice() {
    assert!(start_time(Surface::Plain, false) <= 0.1);
    assert!(start_time(Surface::Plain, true) <= 0.13);
    assert!(start_time(Surface::Ice, false) > 0.5);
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

struct TiltedField {
    ground: Surface,
    down: Vec3,
}

impl VoxelView for TiltedField {
    fn medium(&self, c: CellVec) -> Medium {
        if c.y < 0 {
            Medium::Solid
        } else {
            Medium::Air
        }
    }

    fn surface(&self, _: CellVec) -> Surface {
        self.ground
    }

    fn down(&self) -> Vec3 {
        self.down
    }
}

#[test]
fn slope_threshold_follows_surface_friction_and_zero_load_has_no_impulse() {
    use mw_physics::ContactState;
    let c = PlayerConfig::default();
    let tilt = |deg: f32| {
        let r = deg.to_radians();
        Vec3::new(-r.sin(), -r.cos(), 0.0)
    };
    let step_ground = |ground: Surface, down: Vec3| {
        let w = TiltedField { ground, down };
        let mut b = body(0.0);
        b.on_ground = true;
        b.step(&w, &c, 0.0, &MoveInput::default(), DT);
        b
    };

    // 普通地面（μs=0.90）：20° 静摩擦锁住，45° 打滑；同 20° 换成冰面（μs=0.12）打滑。
    let plain_20 = step_ground(Surface::Plain, tilt(20.0));
    assert_eq!(
        plain_20.contact.as_ref().unwrap().state,
        ContactState::Static
    );
    assert!(plain_20.vel.x.abs() < 1e-6);

    let plain_45 = step_ground(Surface::Plain, tilt(45.0));
    assert_eq!(
        plain_45.contact.as_ref().unwrap().state,
        ContactState::Sliding
    );
    assert!(plain_45.vel.x < 0.0);

    let ice_20 = step_ground(Surface::Ice, tilt(20.0));
    assert_eq!(
        ice_20.contact.as_ref().unwrap().state,
        ContactState::Sliding
    );
    assert!(ice_20.vel.x < 0.0);

    // 零法向载荷（重力方向朝上）时不产生摩擦冲量。
    let unloaded = step_ground(Surface::Plain, Vec3::Y);
    let contact = unloaded.contact.as_ref().unwrap();
    assert_eq!(contact.state, ContactState::None);
    assert_eq!(contact.friction_impulse, [0.0; 3]);
}

#[test]
fn walk_release_stops_monotonically_without_sign_oscillation() {
    let w = dry(Surface::Plain);
    let c = PlayerConfig::default();
    let mut b = body(0.0);
    run(&mut b, &w, forward(false), 1.0);
    let mut prev = b.vel.z;
    assert!(prev < 0.0);
    for _ in 0..120 {
        b.step(&w, &c, 0.0, &MoveInput::default(), DT);
        assert!(b.vel.z <= 0.0, "越零反向：{prev} -> {}", b.vel.z);
        assert!(b.vel.z >= prev - 1e-6, "未单调减速：{prev} -> {}", b.vel.z);
        prev = b.vel.z;
    }
    assert_eq!(prev, 0.0);
}
