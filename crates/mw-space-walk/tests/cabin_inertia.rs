//! 直格舱乘员惯性验收测试（#2484）。
//!
//! 覆盖：
//! - 静止与匀速直线舱滑行/离地对照，走下舱门单次速度换算；
//! - 直线加速 `+4`/`+8` 与反向制动 `-8` 的静/动摩擦阈值、漂移与落后位移，以及坐席锁定；
//! - 未倾斜转弯（`v=10`, `R=20`, `a_c=5`, `N/m=10`）的 `μs=0.6`/`0.2` 对照与协调倾斜；
//! - 零重力飞船 `+Y` 推进 `3` 格/秒² -> 停推归零 -> 空中保留外层速度；
//! - 自由落体舱与乘员不叠加双份重力；舱壁防穿墙。
use mw_motion::{Pose, Quat};
use mw_physics::{ContactState, FrameSample, MaterialDef, MaterialId, FIXED_DT};
use mw_space::{Grid, Mover, Placed};
use mw_space_walk::{step_cabin_occupant, CabinDeck, CabinOccupant};

const STEPS_HALF_SEC: usize = 60;
const STEPS_ONE_SEC: usize = 120;

fn mat(name: &str) -> MaterialId {
    MaterialId(name.to_owned())
}

fn def(mu_s: f32, mu_k: f32) -> MaterialDef {
    MaterialDef {
        static_friction: mu_s,
        kinetic_friction: mu_k,
        restitution: 0.0,
    }
}

fn unit_shoe() -> (MaterialId, MaterialDef) {
    (mat("base:test_shoe"), def(1.0, 1.0))
}

fn pair_deck(mu_s: f32, mu_k: f32) -> CabinDeck {
    // 与 (1.0, 1.0) 默认 sqrt 配对时，给甲板传平方值得到精确的 (mu_s, mu_k)。
    CabinDeck::level(
        mat("base:test_deck"),
        def(mu_s * mu_s, mu_k * mu_k),
        Some(0.0),
    )
}

fn run_steps(occ: &mut CabinOccupant, sample: &FrameSample, deck: &CabinDeck, steps: usize) {
    for _ in 0..steps {
        step_cabin_occupant(occ, sample, deck, &[], [0.0; 3], FIXED_DT).unwrap();
    }
}

#[test]
fn stationary_and_uniform_straight_cabin_match_slide_and_door_exit() {
    let deck = pair_deck(0.4, 0.4);
    let (shoe_id, shoe_def) = unit_shoe();
    let sample = FrameSample::stationary(0, [0.0, -10.0, 0.0]);
    let mut still = CabinOccupant::on_deck([0.0; 3], [4.0, 0.0, 0.0], shoe_id.clone(), shoe_def);
    let mut moving = CabinOccupant::on_deck([0.0; 3], [4.0, 0.0, 0.0], shoe_id, shoe_def);
    run_steps(&mut still, &sample, &deck, STEPS_ONE_SEC);
    run_steps(&mut moving, &sample, &deck, STEPS_ONE_SEC);

    assert!((still.pos_local[0] - 2.0).abs() <= 0.05, "{still:?}");
    assert!((still.pos_local[0] - moving.pos_local[0]).abs() < 1e-12);
    assert!(still.vel_local[0].abs() < 1e-6);

    let cabin_pose = Pose {
        at: [10.0, 0.0, 0.0],
        turn: Quat::IDENTITY,
        velocity: [10.0, 0.0, 0.0],
        spin: [0.0; 3],
    };
    let placed = Placed {
        grid: Grid::Straight,
        pose: cabin_pose,
    };
    // 外层位移 = 舱体 10 + 相对滑行 ~2 ≈ 12。
    let outer = moving.step_off_door(&placed);
    assert!((outer.at[0] - 12.0).abs() <= 0.05, "{outer:?}");
    assert!((outer.velocity[0] - 10.0).abs() <= 0.05, "{outer:?}");
    // 离座/走下舱门与重新进入可逆，速度不重置、不重复叠加。
    let back = CabinOccupant::from_outer(&placed, outer, mat("base:test_shoe"), shoe_def);
    assert!((back.vel_local[0] - moving.vel_local[0]).abs() < 1e-9);
    // 带相对速度离门保留外层合速度。
    let mut runner = CabinOccupant::on_deck([0.0; 3], [3.0, 0.0, 0.0], mat("base:s"), shoe_def);
    runner.jump([0.0, 1.0, 0.0], 2.0);
    let airborne: Mover = runner.step_off_door(&placed);
    assert!((airborne.velocity[0] - 13.0).abs() < 1e-9);
    assert!((airborne.velocity[1] - 2.0).abs() < 1e-9);
}

#[test]
fn linear_horizontal_cabin_hold_slip_brake_and_seated_lock() {
    let deck = pair_deck(0.5, 0.3);
    let (shoe_id, shoe_def) = unit_shoe();
    let sample_4 = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [4.0, 0.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let mut hold = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id.clone(), shoe_def);
    run_steps(&mut hold, &sample_4, &deck, STEPS_HALF_SEC);
    assert!(hold.pos_local[0].abs() < 0.02, "{hold:?}");
    assert_eq!(hold.last_contact.unwrap().state, ContactState::Static);

    let sample_8 = FrameSample {
        origin_accel_local: [8.0, 0.0, 0.0],
        ..sample_4
    };
    let mut slip = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id.clone(), shoe_def);
    run_steps(&mut slip, &sample_8, &deck, STEPS_HALF_SEC);
    assert_eq!(
        slip.last_contact.as_ref().unwrap().state,
        ContactState::Sliding
    );
    assert!((slip.vel_local[0] + 2.5).abs() <= 0.05, "{slip:?}");
    assert!((slip.pos_local[0] + 0.625).abs() <= 0.05, "{slip:?}");

    let sample_brake = FrameSample {
        origin_accel_local: [-8.0, 0.0, 0.0],
        ..sample_4
    };
    let mut brake = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id.clone(), shoe_def);
    run_steps(&mut brake, &sample_brake, &deck, STEPS_HALF_SEC);
    assert!((brake.vel_local[0] - 2.5).abs() <= 0.05, "{brake:?}");
    assert!((brake.pos_local[0] - 0.625).abs() <= 0.05, "{brake:?}");

    // 坐席乘员受刚性约束，始终留在座位上。
    let mut seated = CabinOccupant::seated([1.0, 1.0, 0.0], shoe_id, shoe_def);
    run_steps(&mut seated, &sample_8, &deck, STEPS_HALF_SEC);
    run_steps(&mut seated, &sample_brake, &deck, STEPS_HALF_SEC);
    assert_eq!(seated.pos_local, [1.0, 1.0, 0.0]);
    assert_eq!(seated.vel_local, [0.0; 3]);
    assert!(seated.last_contact.is_none());
}

#[test]
fn unbanked_turn_and_coordinated_bank_respect_effective_accel() {
    let (shoe_id, shoe_def) = unit_shoe();
    // 匀速转弯 v=10, R=20 -> a_c = v²/R = 5 沿 +X 指向圆心，ω = 0.5 rad/s。
    let unbanked = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [5.0, 0.0, 0.0],
        spin_local: [0.0, 0.5, 0.0],
        spin_accel_local: [0.0; 3],
    };
    let mut grip = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id.clone(), shoe_def);
    run_steps(&mut grip, &unbanked, &pair_deck(0.6, 0.4), STEPS_HALF_SEC);
    assert_eq!(
        grip.last_contact.as_ref().unwrap().state,
        ContactState::Static
    );
    assert!(grip.pos_local[0].abs() < 0.02, "{grip:?}");

    let mut slide = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id.clone(), shoe_def);
    run_steps(&mut slide, &unbanked, &pair_deck(0.2, 0.1), STEPS_HALF_SEC);
    assert_eq!(
        slide.last_contact.as_ref().unwrap().state,
        ContactState::Sliding
    );
    assert!(slide.pos_local[0] < -0.1, "应向弯外(-X)滑：{slide:?}");

    // 协调倾斜：机舱向圆心(+X)侧倾 atan(5/10)，即绕 +Z 旋转 -atan(5/10)，随体合成加速度垂直于地板。
    let bank = -5.0_f64.atan2(10.0);
    let pose = Pose {
        at: [0.0; 3],
        turn: Quat::about([0.0, 0.0, 1.0], bank),
        velocity: [0.0, 0.0, -10.0],
        spin: [0.0, 0.5, 0.0],
    };
    let banked =
        mw_physics::frame_sample_from_pose(0, &pose, [0.0, -10.0, 0.0], [5.0, 0.0, 0.0], [0.0; 3]);
    let mut banked_occ = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id, shoe_def);
    run_steps(
        &mut banked_occ,
        &banked,
        &pair_deck(0.0, 0.0),
        STEPS_HALF_SEC,
    );
    assert!(banked_occ.pos_local[0].abs() < 1e-6, "{banked_occ:?}");
    assert!(banked_occ.last_contact.unwrap().normal_load > 11.0);
}

#[test]
fn zero_g_thruster_cutoff_free_fall_and_wall_bounds() {
    let (shoe_id, shoe_def) = unit_shoe();
    let deck = pair_deck(0.5, 0.3);
    // 零重力飞船沿舱内 +Y 加速 3 格/秒² -> 舱底支持载荷 N/m = 3。
    let thrust = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0; 3],
        origin_accel_local: [0.0, 3.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let mut occ = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id.clone(), shoe_def);
    step_cabin_occupant(&mut occ, &thrust, &deck, &[], [0.0; 3], FIXED_DT).unwrap();
    let load = occ.last_contact.as_ref().unwrap().normal_load;
    assert!((load - 3.0).abs() < 1e-4, "N/m 应为 3：{load}");

    // 停推后载荷归零，离地试件保持原有外层速度。
    let coast = FrameSample::stationary(100, [0.0; 3]);
    occ.jump([0.0, 1.0, 0.0], 1.5);
    let placed = Placed {
        grid: Grid::Straight,
        pose: Pose {
            at: [0.0, 20.0, 0.0],
            velocity: [4.0, 12.0, 0.0],
            ..Pose::REST
        },
    };
    let v_outer_before = occ.to_outer(&placed).velocity;
    run_steps(&mut occ, &coast, &deck, STEPS_HALF_SEC);
    assert_eq!(occ.last_contact.as_ref().unwrap().state, ContactState::None);
    assert_eq!(occ.last_contact.as_ref().unwrap().normal_load, 0.0);
    let v_outer_after = occ.to_outer(&placed).velocity;
    assert_eq!(v_outer_before, v_outer_after);

    // 自由落体舱与乘员不叠加双份重力：g = [0,-10,0], a_0 = [0,-10,0] -> N/m = 0。
    let free_fall = FrameSample {
        time_ms: 0,
        origin: [0.0; 3],
        gravity_local: [0.0, -10.0, 0.0],
        origin_accel_local: [0.0, -10.0, 0.0],
        spin_local: [0.0; 3],
        spin_accel_local: [0.0; 3],
    };
    let mut floater = CabinOccupant::on_deck([0.0, 1.0, 0.0], [0.0; 3], shoe_id.clone(), shoe_def);
    run_steps(&mut floater, &free_fall, &deck, STEPS_HALF_SEC);
    assert_eq!(floater.last_contact.as_ref().unwrap().normal_load, 0.0);
    assert!((floater.pos_local[1] - 1.0).abs() < 1e-9);

    // 舱壁边界防止高速滑行穿墙。
    let mut walled = CabinOccupant::on_deck([0.0; 3], [0.0; 3], shoe_id, shoe_def);
    walled.bounds_local = Some(([-0.2, 0.0, -1.0], [1.0, 2.0, 1.0]));
    let hard_accel = FrameSample {
        origin_accel_local: [12.0, 0.0, 0.0],
        ..thrust
    };
    run_steps(&mut walled, &hard_accel, &deck, STEPS_ONE_SEC);
    assert!(walled.pos_local[0] >= -0.2, "不应穿出后舱壁：{walled:?}");
}
