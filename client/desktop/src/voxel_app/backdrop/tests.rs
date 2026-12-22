//! 标题背景安全镜头选取与局内残留清理的单元测试。

use super::*;
use mw_graphics::voxel::{pack::ShaderPack, textures::TileSet};
use std::collections::HashSet;

#[derive(Default)]
struct FakeWorld {
    blocks: HashSet<(i32, i32, i32)>,
    space_cells: HashSet<(i32, i32, i32)>,
    y_range: Option<(i32, i32)>,
}

impl FakeWorld {
    fn fill_flat(&mut self, min_x: i32, max_x: i32, min_z: i32, max_z: i32, top_y: i32) {
        for z in min_z..=max_z {
            for x in min_x..=max_x {
                self.blocks.insert((x, top_y, z));
            }
        }
        self.y_range = Some(match self.y_range {
            Some((lo, hi)) => (lo.min(top_y), hi.max(top_y)),
            None => (top_y, top_y),
        });
    }

    fn set_block(&mut self, x: i32, y: i32, z: i32) {
        self.blocks.insert((x, y, z));
        self.y_range = Some(match self.y_range {
            Some((lo, hi)) => (lo.min(y), hi.max(y)),
            None => (y, y),
        });
    }
}

impl BackdropQuery for FakeWorld {
    fn cell_blocked(&self, x: i32, y: i32, z: i32) -> bool {
        self.blocks.contains(&(x, y, z))
    }

    fn space_blocked(&self, pos: Vec3) -> bool {
        let base = pos.floor().as_ivec3();
        for dy in -1..=1 {
            for dz in -1..=1 {
                for dx in -1..=1 {
                    if self
                        .space_cells
                        .contains(&(base.x + dx, base.y + dy, base.z + dz))
                    {
                        return true;
                    }
                }
            }
        }
        false
    }

    fn loaded_y_range(&self, _cx: i32, _cz: i32) -> Option<(i32, i32)> {
        self.y_range
    }
}

fn assert_orbit_clear(world: &FakeWorld, backdrop: TitleBackdrop) {
    // 模拟 360° 环视与极限宽屏近裁剪角偏移（远大于实际 NEAR=0.035）。
    let probe_radius = 0.25;
    for i in 0..36 {
        let seconds = (i as f32) * (std::f32::consts::TAU / (36.0 * TURN_SPEED));
        let fwd = backdrop.forward_at(seconds).normalize();
        let near_pt = backdrop.eye + fwd * probe_radius;
        let cell = near_pt.floor().as_ivec3();
        assert!(
            !world.cell_blocked(cell.x, cell.y, cell.z),
            "近裁剪面点 {near_pt:?} 穿入方块 ({cell:?})"
        );
        assert!(
            !world.space_blocked(near_pt),
            "近裁剪面点 {near_pt:?} 穿入附着空间"
        );
    }
}

#[test]
fn aligns_to_cell_center_including_negative_coords() {
    let mut world = FakeWorld::default();
    world.fill_flat(-5, 5, -5, 5, 63);
    let b = choose_backdrop(Vec3::new(-1.01, 65.6, 2.99), 0.3, &world);
    assert_eq!(b.eye.x, -1.5);
    assert_eq!(b.eye.z, 2.5);
    assert!((b.eye.y - (64.0 + SURFACE_CLEARANCE_Y)).abs() < 1e-4);
    assert_eq!(b.pitch, WORLD_PITCH);
    assert_orbit_clear(&world, b);
}

#[test]
fn lifts_out_of_cave_and_solid_block() {
    let mut world = FakeWorld::default();
    world.fill_flat(-4, 4, -4, 4, 72);
    // 玩家在地下洞穴 (y=20)
    let cave = choose_backdrop(Vec3::new(0.2, 20.6, 0.8), 0.0, &world);
    assert!(cave.eye.y >= 73.0 + MIN_CLEARANCE_Y);
    assert_orbit_clear(&world, cave);

    // 玩家直接卡在实心方块内部
    world.set_block(0, 12, 0);
    let solid = choose_backdrop(Vec3::new(0.0, 12.0, 0.0), 1.0, &world);
    assert!(solid.eye.y >= 73.0 + MIN_CLEARANCE_Y);
    assert_orbit_clear(&world, solid);
}

#[test]
fn lifts_above_water_and_roof_indoors() {
    let mut world = FakeWorld::default();
    world.fill_flat(-3, 3, -3, 3, 62); // 水面位于 y=62（顶面 63.0）
    let underwater = choose_backdrop(Vec3::new(0.5, 48.0, 0.5), 0.0, &world);
    assert!(underwater.eye.y >= 63.0 + MIN_CLEARANCE_Y);
    assert_orbit_clear(&world, underwater);

    // 室内头顶屋顶位于 y=70
    world.set_block(0, 70, 0);
    let indoors = choose_backdrop(Vec3::new(0.5, 65.6, 0.5), 0.0, &world);
    assert!(indoors.eye.y >= 71.0 + MIN_CLEARANCE_Y);
    assert_orbit_clear(&world, indoors);
}

#[test]
fn clears_adjacent_cliff_and_wall_in_3x3_columns() {
    let mut world = FakeWorld::default();
    world.fill_flat(-3, 3, -3, 3, 63);
    // 邻近列 (x=1, z=-1) 有高达 y=85 的悬崖/墙壁
    for y in 64..=85 {
        world.set_block(1, y, -1);
    }
    let cliff = choose_backdrop(Vec3::new(0.95, 65.6, 0.05), 0.5, &world);
    assert_eq!(cliff.eye.x, 0.5);
    assert_eq!(cliff.eye.z, 0.5);
    assert!(cliff.eye.y >= 86.0 + MIN_CLEARANCE_Y);
    assert_orbit_clear(&world, cliff);
}

#[test]
fn preserves_high_altitude_flight_and_vista_viewpoint() {
    let mut world = FakeWorld::default();
    world.fill_flat(-3, 3, -3, 3, 63);
    let flight = choose_backdrop(Vec3::new(0.3, 150.0, -0.4), 0.7, &world);
    assert_eq!(flight.eye, Vec3::new(0.5, 150.0, -0.5));
    assert_eq!(flight.pitch, WORLD_PITCH);
    assert_orbit_clear(&world, flight);
}

#[test]
fn empty_unloaded_world_stays_clear_with_sky_pitch() {
    let world = FakeWorld::default();
    let empty = choose_backdrop(Vec3::new(10.2, 12.0, -3.7), 0.2, &world);
    assert_eq!(empty.eye, Vec3::new(10.5, 12.0, -3.5));
    assert!((empty.pitch - DEFAULT_PITCH.asin()).abs() < 1e-4);
    assert_orbit_clear(&world, empty);
}

#[test]
fn lifts_above_attached_space_or_ring_without_dropping_to_terrain() {
    let mut world = FakeWorld::default();
    world.fill_flat(-3, 3, -3, 3, 63);
    // 玩家在 y=200 的紧凑大环走廊里，地板 y=198，拱顶 y=201（3×3×3 净空不足）
    for y in [198, 201] {
        world.space_cells.insert((0, y, 0));
    }
    let tight_ring = choose_backdrop(Vec3::new(0.4, 200.0, 0.6), 0.0, &world);
    assert!(
        tight_ring.eye.y >= 203.0,
        "应抬升到大环拱顶上方而非落回地面，实际 y={}",
        tight_ring.eye.y
    );
    assert_orbit_clear(&world, tight_ring);

    // 玩家在更宽敞的高空大环内，3×3×3 已净空时保持当前高空视角不掉回地面
    let mut tall_world = FakeWorld::default();
    tall_world.fill_flat(-3, 3, -3, 3, 63);
    for y in [198, 203] {
        tall_world.space_cells.insert((0, y, 0));
    }
    let tall_ring = choose_backdrop(Vec3::new(0.4, 200.0, 0.6), 0.0, &tall_world);
    assert!(
        (200.0..=202.0).contains(&tall_ring.eye.y),
        "宽敞高空大环应保留在走廊高度附近而非落回地面，实际 y={}",
        tall_ring.eye.y
    );
    assert_orbit_clear(&tall_world, tall_ring);
}

#[test]
fn non_finite_inputs_fall_back_safely() {
    let world = FakeWorld::default();
    let bad = choose_backdrop(Vec3::new(f32::NAN, f32::INFINITY, 0.0), f32::NAN, &world);
    assert_eq!(bad.eye, DEFAULT_EYE);
    assert_eq!(bad.yaw, 0.0);
    assert!(bad.pitch.is_finite());
}

#[test]
fn clear_world_residuals_resets_gpu_state() {
    let Ok(mut gpu) = Renderer::offscreen([64, 64], false) else {
        return;
    };
    gpu.enable_voxels(&TileSet::placeholder(4), &ShaderPack::builtin())
        .expect("着色器包");
    gpu.set_peek(Some(mw_graphics::peek::Peek::Depth));
    if let Some((voxels, _)) = gpu.voxels() {
        voxels.hand_lamp = [1.0, 2.0, 3.0, 1.0];
        voxels.sky_override = Some(mw_scene::voxel::sky::DayCycle(0.5).state());
        voxels.set_submerged(Some(mw_scene::voxel::submerged::Submerged {
            surface: 63.0,
            sky: 1.0,
            lamp: 0.0,
        }));
        voxels.set_rain(1.0, &RainCover::default(), 0.);
        voxels.set_plumes(
            &[mw_scene::voxel::plume::Plume {
                mouth: [0.0, 80.0, 0.0],
                radius: 4.0,
                strength: 1.0,
            }],
            1.0,
        );
    }

    clear_world_residuals(&mut gpu);

    assert_eq!(gpu.peek(), None);
    let (voxels, _) = gpu.voxels().expect("voxel renderer");
    assert_eq!(voxels.hand_lamp, [0.0; 4]);
    assert!(voxels.sky_override.is_none());
}
