//! 粒子模拟单元测试：确定性、寿命到期、容量覆盖、步长一致性、碰撞与档位过滤。

use super::*;

fn no_solid(_: [i32; 3]) -> bool {
    false
}

fn bright(_: [i32; 3]) -> (u8, u8) {
    (7, 13)
}

#[test]
fn seeded_emission_and_step_are_deterministic() {
    let spec = block_break([1.5, 4.5, -2.5], 12, 24);
    let run = || {
        let mut sys = ParticleSystem::with_seed(42);
        sys.emit(&spec);
        for _ in 0..10 {
            sys.step(0.016, no_solid, bright);
        }
        let mut out = Vec::new();
        sys.collect_into(&mut out);
        out
    };
    let a = run();
    let b = run();
    assert_eq!(a.len(), 24);
    assert_eq!(a, b);
    assert_eq!((a[0].block_light, a[0].sky_light), (7, 13));
}

#[test]
fn ring_buffer_overwrites_oldest_without_growing() {
    let mut sys = ParticleSystem::new(4, 9);
    let base_cap = sys.capacity();
    for i in 0..6 {
        sys.push(Particle {
            pos: [i as f32, 1.0, 0.0],
            max_life: 2.0,
            ..Particle::empty()
        });
    }
    assert_eq!(sys.capacity(), base_cap);
    assert_eq!(sys.active_count(), 4);
    let xs: Vec<i32> = sys.active().map(|p| p.pos[0] as i32).collect();
    assert_eq!(xs, vec![4, 5, 2, 3]);
}

#[test]
fn particles_expire_precisely_at_lifetime() {
    let mut sys = ParticleSystem::new(8, 1);
    sys.push(Particle {
        pos: [0.0, 5.0, 0.0],
        max_life: 0.25,
        ..Particle::empty()
    });
    sys.step(0.10, no_solid, bright);
    assert_eq!(sys.active_count(), 1);
    sys.step(0.10, no_solid, bright);
    assert_eq!(sys.active_count(), 1);
    sys.step(0.06, no_solid, bright);
    assert_eq!(sys.active_count(), 0);
}

#[test]
fn single_33ms_step_matches_three_11ms_steps() {
    let make = || {
        let mut sys = ParticleSystem::new(16, 123);
        sys.push(Particle {
            pos: [1.0, 10.0, -3.0],
            prev_pos: [1.0, 10.0, -3.0],
            vel: [2.5, 4.0, -1.7],
            age: 0.0,
            max_life: 2.0,
            size: 0.1,
            end_size: 0.05,
            color: [1.0; 4],
            source: ParticleSource::Sprite(ParticleSprite::Spark),
            gravity: 1.4,
            drag: 1.5,
            collide: false,
            block_light: 0,
            sky_light: 15,
            spin: 0.0,
            uv: [0.0, 0.0, 1.0, 1.0],
        });
        sys
    };
    let mut once = make();
    once.step(0.033, no_solid, bright);
    let mut thrice = make();
    for _ in 0..3 {
        thrice.step(0.011, no_solid, bright);
    }
    let a = once.active().next().unwrap();
    let b = thrice.active().next().unwrap();
    for i in 0..3 {
        assert!((a.pos[i] - b.pos[i]).abs() < 1e-4, "pos[{i}] mismatch");
        assert!((a.vel[i] - b.vel[i]).abs() < 1e-4, "vel[{i}] mismatch");
    }
    assert!((a.age - b.age).abs() < 1e-6);
}

#[test]
fn collision_stops_particle_on_landing() {
    let mut sys = ParticleSystem::new(4, 7);
    sys.push(Particle {
        pos: [0.5, 1.1, 0.5],
        prev_pos: [0.5, 1.1, 0.5],
        vel: [1.0, -5.0, 0.0],
        max_life: 2.0,
        gravity: 1.0,
        collide: true,
        ..Particle::empty()
    });
    sys.step(0.05, |c| c[1] < 1, bright);
    let p = sys.active().next().unwrap();
    assert_eq!(p.vel, [0.0; 3]);
    assert!((p.pos[1] - 1.02).abs() < 1e-4);
}

#[test]
fn off_level_emits_zero_and_reduced_emits_fewer() {
    let spec = block_break([0.0; 3], 3, 24);
    let mut sys = ParticleSystem::new(64, 5);
    sys.set_level(ParticleLevel::All);
    sys.emit(&spec);
    let all_n = sys.active_count();

    sys.clear();
    sys.set_level(ParticleLevel::Reduced);
    sys.emit(&spec);
    let reduced_n = sys.active_count();

    sys.set_level(ParticleLevel::Off);
    sys.emit(&spec);
    let mut drawn = Vec::new();
    sys.collect_into(&mut drawn);
    assert_eq!(all_n, 24);
    assert!(reduced_n > 0 && reduced_n < all_n);
    assert_eq!(sys.active_count(), 0);
    assert!(drawn.is_empty());
}
