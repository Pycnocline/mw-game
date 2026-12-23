//! 占好几格的整机在真实一局里：只放主格也会补齐，点哪一格都是同一台，缺一角就整台倒下；造型随机器状态动。
#![cfg(feature = "factory")]
#[allow(dead_code)]
mod common;

use common::cfg;
use mw_machine::machine_bodies::hulls;
use mw_play::{conduit_group, VoxelGame};
use mw_player::FrameInput;
use mw_scene::voxel::{models::Models, parts_spec::Templates, rig::Look};
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::collections::BTreeMap;
use std::time::Duration;

/// 大型发电设备的部件：只占自己那一格，画得高是为了在厂房里认得出来。
const DRAWN_TALL: [&str; 9] = [
    "base:turbine_hp_casing_t6",
    "base:turbine_lp_casing_t6",
    "base:turbine_generator_t6",
    "base:turbine_exciter_t6",
    "base:pool_rod_drive_t6",
    "base:pool_refueler_t6",
    "base:basin_cooling_pump_t6",
    "base:basin_hoist_t6",
    "base:cask_crane_t6",
];

fn models() -> Models {
    let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/packs/default/");
    let read = |f: &str| std::fs::read_to_string(format!("{dir}{f}")).unwrap();
    let templates = Templates::parse(&read("models/templates.json")).unwrap();
    let blocks = read("blocks.json");
    let mut models = Models::from_pack(&templates, &blocks, &conduit_group).unwrap();
    let rigs = mw_scene::voxel::rig::book::topics(dir.as_ref()).unwrap();
    models.add_rigs(&blocks, &rigs).unwrap();
    models
}

fn run(g: &mut VoxelGame, frames: usize) {
    for _ in 0..frames {
        g.frame(&FrameInput::default(), 1. / 60.);
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// 一局，和玩家头顶上方一块空地。
fn game() -> (VoxelGame, BlockPos) {
    let mut g = VoxelGame::open_with(&models(), None, 7, cfg()).unwrap();
    for _ in 0..600 {
        run(&mut g, 10);
        let p = g.player().body.pos.floor().as_ivec3();
        let at = BlockPos::new(p.x, p.y + 6, p.z);
        let ready = |d: [i32; 3]| g.block(at.offset(d)) == Some(AIR);
        if g.player().body.on_ground && ready([4, 4, 4]) && ready([-4, 0, -4]) {
            return (g, at);
        }
    }
    panic!("世界没有载入");
}

fn put(g: &mut VoxelGame, at: BlockPos, name: &str) {
    let id = g.registry().lookup(name).unwrap();
    assert!(g.set_block(at, id).is_some(), "{name} 没放上");
}

#[test]
fn every_rig_of_the_default_pack_fills_exactly_the_cells_its_machine_takes() {
    let models = models();
    let rigs: BTreeMap<&str, [i32; 3]> = models
        .rigs
        .blocks()
        .map(|(block, _, rig)| (block, rig.size.map(|n| n as i32)))
        .collect();
    let hulls: BTreeMap<String, [i32; 3]> = hulls()
        .iter()
        .map(|h| (format!("base:{}", h.block), h.size))
        .collect();
    let hulls: BTreeMap<&str, [i32; 3]> = hulls.iter().map(|(n, s)| (n.as_str(), *s)).collect();
    // 远行的部件不是机器：一格一件，靠摆放拼出整体。
    let (parts, machines): (BTreeMap<&str, [i32; 3]>, BTreeMap<_, _>) = rigs
        .into_iter()
        .partition(|(block, _)| block.starts_with("base:voyage_"));
    assert!(parts.values().all(|size| *size == [1, 1, 1]), "{parts:?}");
    let machines: BTreeMap<_, _> = machines
        .into_iter()
        .filter(|(block, _)| !DRAWN_TALL.contains(block))
        .collect();
    assert_eq!(machines, hulls);
}

#[test]
fn machines_left_without_a_picture_are_counted() {
    let full = VoxelGame::open_with(&models(), None, 7, cfg()).unwrap();
    assert_eq!(full.undrawn_machines(), 0);
    // 旧资源文件夹里没有造型：占几格的都算缺，一格的照旧画方块、不算。
    let bare = VoxelGame::open_with(&Models::default(), None, 7, cfg()).unwrap();
    let large = hulls().iter().filter(|h| h.size != [1, 1, 1]).count();
    assert!(large > 50);
    assert_eq!(bare.undrawn_machines(), large);
}

#[test]
fn a_lone_home_cell_grows_into_the_whole_machine_and_falls_as_one() {
    let (mut g, at) = game();
    put(&mut g, at, "base:press_t3");
    run(&mut g, 4);
    // 三格宽、四格高、两格深，去掉左上角空着的两格。
    let corner = at.offset([1, 3, 1]);
    assert_eq!(g.machine_home(corner), at);
    assert_eq!(g.block(at.offset([-1, 3, 0])), Some(AIR), "空着的格子不占");
    let outline = g.outline_groups([corner.x, corner.y, corner.z]);
    assert_eq!(outline.concat().len(), 22);
    assert!(g.industry().unwrap().is_machine(at));
    assert_eq!(g.rig_stands().len(), 1);

    g.set_block(corner, AIR);
    run(&mut g, 4);
    for off in [[0, 0, 0], [-1, 0, 0], [1, 2, 1]] {
        assert_eq!(g.block(at.offset(off)), Some(AIR), "{off:?} 应随整台倒下");
    }
    assert!(!g.industry().unwrap().is_machine(at));
    assert!(g.rig_stands().is_empty());
}

#[test]
fn the_rig_moves_while_the_machine_works_and_stops_with_it() {
    let (mut g, at) = game();
    put(&mut g, at, "base:press");
    put(&mut g, at.offset([1, 0, 0]), "base:cable_t1");
    put(&mut g, at.offset([2, 0, 0]), "base:generator");
    run(&mut g, 20);
    assert_eq!(g.rig_stands()[0].placed.look, Look::Idle);
    let ind = g.industry().unwrap();
    let ingot = ind.items().id("iron_ingot").unwrap().0;
    assert!(ind.add_fuel(at.offset([2, 0, 0]), "coal", 8) > 0);
    ind.with_machine(at, |it| it.input.insert(ingot, 2));
    let mut turned = 0.;
    for _ in 0..40 {
        run(&mut g, 5);
        let stand = g.rig_stands()[0];
        if stand.placed.look == Look::Run {
            turned = stand.placed.seconds;
        }
    }
    assert!(turned > 0.2, "开工时部件要动：{turned}");
    run(&mut g, 600);
    g.rig_stands();
    run(&mut g, 20);
    let stopped = g.rig_stands()[0].placed;
    run(&mut g, 60);
    let later = g.rig_stands()[0].placed;
    assert_eq!((stopped.look, later.look), (Look::Idle, Look::Idle));
    assert_eq!(stopped.seconds, later.seconds, "没料了就停在原地");
}

#[test]
fn a_windmill_turns_in_the_open_and_drives_the_machine_at_its_foot() {
    let (mut g, at) = game();
    // 世界里可能有树，先把头顶清空。
    for y in 0..40 {
        for x in -1..=1 {
            g.set_block(at.offset([x, y, 0]), AIR);
        }
    }
    put(&mut g, at, "base:wind_hub");
    let mill = at.offset([1, 0, 0]);
    put(&mut g, mill, "base:crusher");
    run(&mut g, 40);
    assert_eq!(
        g.machine_home(at.offset([1, 3, 0])),
        at,
        "叶片那一格也是风机"
    );
    assert_eq!(g.machine_home(mill), mill, "立柱脚边放得下机器");
    let look = |g: &mut VoxelGame| {
        // 造型从占地的西北角算起，风机的在粉碎机西边。
        let stands = g.rig_stands();
        let west = |a: &f32, b: &f32| a.total_cmp(b);
        let hub = stands
            .iter()
            .min_by(|a, b| west(&a.placed.at[0], &b.placed.at[0]));
        hub.expect("风机有造型").placed.look
    };
    assert_eq!(look(&mut g), Look::Run, "没人用它的力，叶片照样转");
    let ind = g.industry().unwrap();
    let id = |key: &str| ind.items().id(key).unwrap();
    let (ore, dust) = (id("copper_ore").0, id("copper_dust").0);
    ind.with_machine(mill, |m| m.input.insert(ore, 2));
    run(&mut g, 1200);
    let made = g.industry().unwrap();
    let made = made.read_machine(mill, |m| m.output.count(dust));
    assert!(made.unwrap() > 0, "风机直接带动旁边的粉碎机");
    put(&mut g, at.offset([0, 6, 0]), "base:stone");
    run(&mut g, 60);
    assert_eq!(look(&mut g), Look::Idle, "盖上顶就停");
}

#[test]
fn a_blueprint_copies_a_whole_machine_once_and_needs_room_for_all_of_it() {
    let (mut g, at) = game();
    put(&mut g, at, "base:press_t3:east");
    run(&mut g, 4);
    let bp = g
        .blueprint_copy(at.offset([-3, 0, -3]), at.offset([3, 3, 3]))
        .unwrap();
    assert_eq!(bp.cells.iter().filter(|c| **c > 0).count(), 1, "只记主格");
    let origin = at.offset([-3, 5, -3]);
    let home = at.offset([0, 5, 0]);
    let taken = home.offset([0, 2, 1]);
    put(&mut g, taken, "base:stone");
    let report = g.blueprint_paste(&bp, origin, None);
    assert_eq!((report.placed, report.blocked), (0, 1), "有一格被占就不放");
    g.set_block(taken, AIR);
    assert_eq!(g.blueprint_paste(&bp, origin, None).placed, 1);
    run(&mut g, 4);
    assert_eq!(g.machine_home(taken), home, "补齐后朝向和原来一样");
}

#[test]
fn a_pipe_into_any_cell_feeds_the_machine() {
    let (mut g, at) = game();
    put(&mut g, at, "base:press_t3");
    run(&mut g, 4);
    // 两头都是机器时货从坐标小的一头流向大的一头。
    let source = at.offset([-4, 0, 1]);
    put(&mut g, source, "base:crusher");
    put(&mut g, at.offset([-3, 0, 1]), "base:pipe_t0");
    put(&mut g, at.offset([-2, 0, 1]), "base:pipe_t0");
    run(&mut g, 4);
    let ind = g.industry().unwrap();
    let ingot = ind.items().id("iron_ingot").unwrap().0;
    ind.with_machine(source, |m| m.output.insert(ingot, 4));
    let mut got = 0;
    for _ in 0..60 {
        run(&mut g, 10);
        let ind = g.industry().unwrap();
        got = ind.with_machine(at, |it| it.input.count(ingot)).unwrap();
        if got == 4 {
            break;
        }
    }
    assert_eq!(got, 4, "货从后排那一格进主格的机器");
}

#[test]
fn machines_behind_the_camera_and_far_away_are_left_out() {
    use glam::{Mat4, Vec3};
    use mw_scene::voxel::{rig::crowd::Viewpoint, Frustum};
    let (mut g, at) = game();
    put(&mut g, at, "base:press_t3");
    run(&mut g, 4);
    let home = Vec3::new(at.x as f32, at.y as f32, at.z as f32);
    let mut count = |away: f32, facing: Vec3| {
        let eye = home + Vec3::X * away;
        let look = Mat4::look_to_rh(eye, facing, Vec3::Y);
        let frustum = Frustum::from_view_proj(Mat4::perspective_rh(1.2, 1.5, 0.1, 500.) * look);
        g.rig_stands_seen(&Viewpoint { eye, frustum }).len()
    };
    assert_eq!(count(150., Vec3::NEG_X), 1, "远处在画面里");
    assert_eq!(count(150., Vec3::X), 0, "远处在背后");
    assert_eq!(count(20., Vec3::X), 1, "近处在背后，影子还可能看得见");
}

#[test]
fn a_machine_on_a_vehicle_is_drawn_where_the_vehicle_is() {
    let (mut g, at) = game();
    let core = g.build_vehicle("car", at).unwrap();
    let above = (1..8).map(|y| core.offset([0, y, 0]));
    let roof = above.filter(|p| g.block(*p) != Some(AIR)).last().unwrap();
    let spot = roof.offset([0, 1, 0]);
    put(&mut g, spot, "base:crusher");
    run(&mut g, 4);
    let on_ground = g.rig_stands();
    assert_eq!(on_ground.len(), 1);

    let key = g.launch_vehicle(core).unwrap();
    let corner = [spot.x, spot.y, spot.z].map(f64::from);
    let inside = g.vehicle_pose(key).unwrap().point_in(corner);
    let mut leaned: f32 = 0.;
    for _ in 0..60 {
        run(&mut g, 2);
        let eye = g.player().body.pos.as_vec3();
        g.space_draws(eye, 1000.);
        let stands = g.rig_stands();
        let [stand] = stands[..] else {
            panic!("车上那台应当还画着，而且只画一台：{stands:?}");
        };
        let pose = g.vehicle_pose(key).unwrap();
        let want = pose.point_out(inside).map(|v| v as f32);
        let off = glam::Vec3::from(want).distance(stand.placed.at.into());
        assert!(off < 1e-2, "机器离开了它在车上的那一格：{off}");
        leaned = leaned.max(stand.placed.tilt.angle_between(glam::Quat::IDENTITY));
        assert_eq!(stand.placed.look, Look::Idle, "没料没电，停着不动");
    }
    assert!(leaned > 1e-3, "车从空中落到地上总会歪一下：{leaned}");
}
