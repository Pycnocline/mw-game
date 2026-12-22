use super::*;

fn walk(walkers: &mut Walkers, speed: f32, mut p: Person) -> Pose {
    let mut pose = Pose::default();
    for _ in 0..90 {
        p.feet.x += speed / 60.;
        pose = walkers.update(1. / 60., &[p])[0];
    }
    pose
}

#[test]
fn legs_swing_while_walking_and_close_when_standing() {
    let mut walkers = Walkers::default();
    let mut p = Person::standing(1, Vec3::ZERO, 0.);
    let mut widest = 0.0_f32;
    for _ in 0..120 {
        p.feet.x += WALK / 60.;
        let pose = walkers.update(1. / 60., &[p])[0];
        assert!(pose.hip[0] * pose.hip[1] <= 1e-6, "两腿一前一后");
        widest = widest.max(pose.hip[0].abs());
    }
    assert!(widest > 0.45, "走动时迈步，最大 {widest}");
    let still = walk(&mut walkers, 0., p);
    assert!(still.hip[0].abs() < 0.01 && still.knee[0].abs() < 0.01);
}

#[test]
fn a_floor_that_carries_people_does_not_move_their_legs() {
    let mut walkers = Walkers::default();
    let mut p = Person::standing(1, Vec3::ZERO, 0.);
    p.pace = Some(0.);
    for _ in 0..60 {
        p.feet.x += 2. / 60.;
        let pose = walkers.update(1. / 60., &[p])[0];
        assert!(pose.hip[0].abs() < 0.01);
    }
}

#[test]
fn swimming_and_flying_fast_lay_the_body_down() {
    let base = Person::standing(1, Vec3::ZERO, 0.);
    let swim = Person {
        swimming: true,
        ..base
    };
    assert!(walk(&mut Walkers::default(), 2.5, swim).prone < -1.2);
    let fly = Person {
        flying: true,
        ..base
    };
    assert!(walk(&mut Walkers::default(), 20., fly).prone < -1.);
    assert!(walk(&mut Walkers::default(), 0., fly).prone.abs() < 0.01);
}

#[test]
fn head_turns_before_the_body_does() {
    let mut walkers = Walkers::default();
    let mut p = Person::standing(1, Vec3::ZERO, 0.);
    walkers.update(0.1, &[p]);
    p.yaw = 0.5;
    let pose = walkers.update(0.1, &[p])[0];
    assert_eq!(pose.yaw, 0.);
    assert!((pose.head[0] - 0.5).abs() < 1e-4);
    p.yaw = 2.;
    let pose = walkers.update(0.1, &[p])[0];
    assert!((turn(pose.yaw, p.yaw) - NECK).abs() < 1e-4);
}
