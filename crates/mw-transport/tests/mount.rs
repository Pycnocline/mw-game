use glam::Vec3;
use mw_player::testing::GridView;
use mw_transport::{Mount, MountDrive, MountParams};

const FORWARD: MountDrive = MountDrive {
    throttle: 1.0,
    turn: 0.0,
    jump: false,
};

fn run(m: &mut Mount, v: &GridView, d: MountDrive, secs: f32) {
    let p = MountParams::default();
    for _ in 0..(secs * 60.0) as u32 {
        m.step(v, &p, d, 1.0 / 60.0);
    }
}

#[test]
fn climbs_one_block_but_stops_at_a_two_block_wall() {
    let mut v = GridView::flat();
    for x in -2..=2 {
        for z in -6..=-4 {
            v.block(x, 0, z);
        }
        for y in 0..=2 {
            v.block(x, y, -12);
        }
    }
    let mut m = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut m, &v, FORWARD, 0.7);
    assert!(m.pos.z < -3.0 && m.pos.y > 0.9, "{:?}", m.pos);
    run(&mut m, &v, FORWARD, 4.0);
    assert!(m.pos.z > -11.0 && m.pos.z < -10.4, "{:?}", m.pos);
    assert!(m.pos.y.abs() < 0.05, "{:?}", m.pos);
}

#[test]
fn a_jump_peaks_near_the_same_height_under_the_shared_gravity() {
    let v = GridView::flat();
    let mut m = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut m, &v, MountDrive::default(), 0.1);
    let jump = MountDrive {
        jump: true,
        ..Default::default()
    };
    let p = MountParams::default();
    assert_eq!(p.gravity, mw_transport::GRAVITY);
    let mut peak = 0.0f32;
    m.step(&v, &p, jump, 1.0 / 60.0);
    for _ in 0..60 {
        m.step(&v, &p, MountDrive::default(), 1.0 / 60.0);
        peak = peak.max(m.pos.y as f32);
    }
    // 7.6²/(2·20) ≈ 1.44，离散步进少半步。
    assert!((1.3..1.45).contains(&peak), "{peak}");
}

#[test]
fn jumps_only_from_the_ground() {
    let v = GridView::flat();
    let mut m = Mount::new(Vec3::new(0.5, 0.0, 0.5), 0.0);
    run(&mut m, &v, MountDrive::default(), 0.1);
    let jump = MountDrive {
        jump: true,
        ..Default::default()
    };
    run(&mut m, &v, jump, 0.2);
    assert!(m.pos.y > 1.0, "{:?}", m.pos);
    run(&mut m, &v, MountDrive::default(), 2.0);
    assert!(m.grounded && m.pos.y.abs() < 0.05);
}
