use super::*;
use serde_json::{json, Value};

fn simulate(world: &mut World, input: Motion, steps: u32) {
    for _ in 0..steps {
        world.step(input, 1.0 / 120.0);
        assert!(!world.body_collides());
    }
}

#[test]
fn starter_order_resumes_after_an_outage_without_duplicate_delivery() {
    let mut w = World::new(true);
    assert_eq!(w.links(), 31);
    assert_eq!(w.live.len(), 6);
    assert_eq!(w.output, [[1, 0, 0], [2, 0, 0], [3, 0, 0], [4, 0, 0]]);
    assert_eq!(w.transfer, [[-2, 0, 0], [-1, 0, 0], [0, 0, 0], [1, 0, 0]]);
    let before = w.view();
    assert_eq!(before["now_ms"], 385_000);
    assert_eq!(before["delivered"], 3_000);
    assert_eq!(before["orders"][0]["eta_ms"], 1_225_000);
    let revision = w.revision;
    w.toggle_power().unwrap();
    assert_ne!(w.revision, revision);
    assert_eq!(w.links(), 28);
    assert!(w.live.is_empty());
    w.advance(90_000);
    let paused = w.view();
    assert!(paused["orders"][0]["eta_ms"].is_null());
    for field in ["press_progress_ms", "assembly_progress_ms", "delivered"] {
        assert_eq!(paused[field], before[field]);
    }

    let mut resumed = World::restore(&w.save()).unwrap();
    assert_eq!(resumed.view(), paused);
    resumed.toggle_power().unwrap();
    assert_eq!(resumed.view()["orders"][0]["eta_ms"], 1_315_000);
    resumed.advance(840_000);
    assert_eq!(resumed.view()["orders"][0]["status"], "complete");
    resumed.command("collect", 0).unwrap();
    let mut restored = World::restore(&resumed.save()).unwrap();
    restored.command("collect", 0).unwrap();
    assert_eq!(restored.view()["collected"], 10_000);
    assert_eq!(restored.view()["stock"], 0);
}

fn place_on_floor(w: &mut World, x: i32, z: i32, block: Block) {
    let direction = (Vec3::new(x as f32 + 0.5, 0.0, z as f32 + 0.5) - w.eye).normalize();
    w.yaw = direction.x.atan2(-direction.z);
    w.pitch = direction.y.asin();
    assert_eq!(w.target(), Some([x, -1, z]));
    w.edit(false, block).unwrap();
    assert_eq!(w.blocks[&[x, 0, z]], block);
}

#[test]
fn build_from_scratch_then_disconnect_and_repair_a_loaded_pipe() {
    use Block::*;
    let mut w = World::new(false);
    assert_eq!(w.links(), 0);
    assert!(w.command("links", 31).is_err());
    assert!(w.toggle_power().is_err());
    w.eye = Vec3::new(0.5, 3.2, 4.5);
    w.flying = true;
    for x in -3..=1 {
        place_on_floor(&mut w, x, -1, Cable);
    }
    let line = [
        Generator, Cable, Press, Pipe, Pipe, Assembler, Pipe, Pipe, Warehouse,
    ];
    for (index, block) in line.into_iter().enumerate() {
        place_on_floor(&mut w, index as i32 - 4, 0, block);
    }
    assert_eq!(w.blocks, World::new(true).blocks);
    assert_eq!(w.links(), 31);
    w.command("order", 100).unwrap();
    w.advance(18_000);
    assert_eq!(w.view()["transit_progress_ms"], json!([8_000]));
    w.home();
    assert_eq!(w.target(), Some([0, 0, 0]));
    w.edit(true, Pipe).unwrap();
    assert_eq!(w.links(), 27);
    assert!(w.transfer.is_empty());
    assert_eq!(w.output.len(), 4);
    w.advance(50_000);
    assert_eq!(w.view()["transit_progress_ms"], json!([8_000]));
    assert_eq!(w.view()["blocked_reason"], "pipe_broken");
    w.undo().unwrap();
    assert_eq!(w.view()["orders"][0]["eta_ms"], 87_000);
    w.advance(19_000);
    assert_eq!(w.view()["stock"], 100);
    w.edit(true, Pipe).unwrap();
    w.edit(false, Pipe).unwrap();
    assert_eq!(w.links(), 31);
    assert_eq!(w.view()["stock"], 100);
}

#[test]
fn terminals_do_not_relay_power_or_transport_items_by_contact() {
    use Block::*;
    let mut w = World::new(false);
    w.blocks.extend([
        ([-1, 0, 0], Generator),
        ([0, 0, 0], Press),
        ([0, 1, 0], Assembler),
        ([1, 1, 0], Warehouse),
        ([0, 0, 1], Cable),
        ([0, 1, 1], Cable),
    ]);
    w.reconnect();
    assert_eq!(w.links(), 16);
    assert!(w.live.is_empty());
    w.blocks.insert([-1, 0, 1], Cable);
    w.reconnect();
    assert_eq!(w.links(), 19);
    w.blocks.insert([0, 0, -1], Pipe);
    w.blocks.insert([0, 1, -1], Pipe);
    w.reconnect();
    assert_eq!(w.links(), 23);
    assert!(w.output.is_empty());
}

#[test]
fn restoring_rejects_corrupt_layout_camera_and_factory() {
    let save = World::new(true).save();
    let data: Value = serde_json::from_str(&save).unwrap();
    assert_eq!(World::restore(&save).unwrap().save(), save);
    assert!(World::restore(&save[..save.len() - 1]).is_err());
    for (field, bad) in [
        ("version", json!(2)),
        ("eye", json!([0.5, 0.5, 0.5])),
        ("pitch", json!(2.0)),
        ("power", json!(false)),
        ("factory", json!("{}")),
    ] {
        let mut corrupt = data.clone();
        corrupt[field] = bad;
        assert!(World::restore(&corrupt.to_string()).is_err(), "{field}");
    }
    for extra in [
        data["blocks"][0].clone(),
        json!([[0, 2, 2], "generator"]),
        json!([[0, -4, 2], "rock"]),
    ] {
        let mut corrupt = data.clone();
        corrupt["blocks"].as_array_mut().unwrap().push(extra);
        assert!(World::restore(&corrupt.to_string()).is_err());
    }
}

#[test]
fn build_range_player_clearance_and_respawn() {
    let mut w = World::new(false);
    w.eye.z = 6.5;
    w.pitch = -std::f32::consts::FRAC_PI_2;
    assert_eq!(w.target(), Some([1, -1, 6]));
    assert!(w.edit(false, Block::Plate).is_err());
    assert!(w.undo().is_err());
    w.edit(true, Block::Grass).unwrap();
    simulate(&mut w, Motion::default(), 60);
    assert!(w.undo().is_err());
    w.home();
    w.undo().unwrap();
    w.blocks.insert([1, 0, 6], Block::Plate);
    w.home();
    assert!((w.eye.y - 2.62).abs() < 0.001);
    w.eye.y = 10.0;
    w.pitch = -std::f32::consts::FRAC_PI_2;
    assert!(w.target().is_none());
    assert!(w.edit(true, Block::Plate).is_err());
}

#[test]
fn walking_sprinting_collision_jump_and_flight() {
    let mut w = World::new(true);
    w.yaw = 0.0;
    let forward = Motion {
        forward: 1.0,
        ..Motion::default()
    };
    simulate(&mut w, forward, 60);
    let walking_z = w.eye.z;
    w.home();
    w.yaw = 0.0;
    simulate(
        &mut w,
        Motion {
            sprint: true,
            ..forward
        },
        60,
    );
    assert!(w.eye.z < walking_z);
    simulate(&mut w, forward, 180);
    assert!((1.27..1.33).contains(&w.eye.z));
    simulate(
        &mut w,
        Motion {
            jump: true,
            ..forward
        },
        30,
    );
    assert!(w.eye.y > 2.62 && w.eye.z < 1.3);
    simulate(&mut w, Motion::default(), 90);
    assert!(w.eye.z > 0.3 && w.eye.z < 1.1);
    assert!((w.eye.y - 2.62).abs() < 0.001);
    w.flying = true;
    simulate(
        &mut w,
        Motion {
            jump: true,
            ..Motion::default()
        },
        60,
    );
    assert!((w.eye.y - 5.12).abs() < 0.001);
    simulate(
        &mut w,
        Motion {
            sneak: true,
            ..Motion::default()
        },
        120,
    );
    assert!((w.eye.y - 2.62).abs() < 0.001);
}

#[test]
fn sneak_stops_at_the_edge_until_released() {
    let mut w = World::new(false);
    w.yaw = 0.0;
    w.blocks.remove(&[1, -1, 5]);
    let forward = Motion {
        forward: 1.0,
        ..Motion::default()
    };
    simulate(
        &mut w,
        Motion {
            sneak: true,
            ..forward
        },
        240,
    );
    assert!((5.7..5.75).contains(&w.eye.z));
    assert_eq!(w.eye.y, 1.27);
    simulate(&mut w, forward, 30);
    assert!(w.eye.y < 1.6);
}

#[test]
fn cancelled_order_releases_reservations_but_started_work_reaches_stock() {
    let mut world = World::new(true);
    world.command("cancel", 1).unwrap();
    let cancelled = world.view();
    assert_eq!(cancelled["orders"][0]["status"], "cancelled");
    assert_eq!(cancelled["reserved"], 0);
    assert_eq!(cancelled["delivered"], 3_000);
    world.command("supply", 100).unwrap();
    world.advance(150_000);
    assert_eq!(world.view()["orders"][0]["delivered"], 3_000);
    assert_eq!(world.view()["stock"], 3_900);
    assert_eq!(world.view()["raw"], 16_200);
}

#[test]
fn lowest_floor_allows_rebuilding_but_cannot_be_removed() {
    let mut world = World::new(false);
    world.eye.z = 6.5;
    world.pitch = -std::f32::consts::FRAC_PI_2;
    for y in (-3..=-1).rev() {
        assert_eq!(world.target(), Some([1, y, 6]));
        world.edit(true, Block::Grass).unwrap();
    }
    assert_eq!(world.target(), None);
    assert!(world.edit(true, Block::Grass).is_err());
    world.edit(false, Block::Grass).unwrap();
    assert_eq!(world.blocks[&[1, -3, 6]], Block::Grass);
}
