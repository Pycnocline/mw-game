use super::*;
use mw_scene::voxel::models::Models;
use mw_world::{BlockDef, Chunk, Registry, AIR};

const RIGS: &str = r#"{"mill":{"size":[3,2,2],"groups":[]}}"#;
const BLOCKS: &str = r#"{"blocks":{"base:mill":{"rig":"mill"}}}"#;
const HOME: BlockPos = BlockPos::new(8, 4, 8);

fn setup() -> (Registry, Models, World, BlockId) {
    let mut registry = Registry::new();
    let cells: Vec<[i32; 3]> = (-1..=1)
        .flat_map(|x| (0..2).flat_map(move |y| (0..2).map(move |z| [x, y, z])))
        .filter(|c| *c != [0; 3])
        .collect();
    let mill = registry
        .register_body(BlockDef::solid("base:mill", 1), &cells)
        .unwrap();
    let mut models = Models::default();
    models.add_rigs(BLOCKS, &[RIGS]).unwrap();
    hide_blocks(&mut registry, &models).unwrap();
    let mut world = World::new();
    world.insert_chunk(HOME.chunk(), Chunk::filled(AIR));
    world.drain_events();
    (registry, models, world, mill)
}

fn put(rigs: &mut RigStands, world: &mut World, registry: &Registry, models: &Models, id: BlockId) {
    world.set_block_with(HOME, id, registry);
    let events = world.drain_events();
    rigs.note(world, &kinds_of(registry, models), &events);
}

/// 地上的机器，角落就是占地的西、下、北角。
fn corner(at: BlockPos, kind: &Kind) -> Option<([f32; 3], glam::Quat)> {
    let at = at.offset(kind.corner);
    Some(([at.x, at.y, at.z].map(|v| v as f32), glam::Quat::IDENTITY))
}

#[test]
fn a_turned_machine_stands_on_the_cells_it_takes() {
    let (registry, models, mut world, mill) = setup();
    let mut rigs = RigStands::default();
    for turn in 0..4 {
        let id = BlockId(mill.0 + turn);
        put(&mut rigs, &mut world, &registry, &models, id);
        let stands = rigs.stands(1, |_| Some(200), corner, |_, _| (Look::Idle, [0; 2]));
        let [stand] = stands[..] else {
            panic!("应当只有一台：{stands:?}");
        };
        let cells = mw_world::body::cells_of(&registry, HOME, id).chain([HOME]);
        let cells: Vec<BlockPos> = cells.collect();
        let low = |f: fn(&BlockPos) -> i32| cells.iter().map(f).min().unwrap() as f32;
        assert_eq!(
            stand.placed.at,
            [low(|p| p.x), low(|p| p.y), low(|p| p.z)],
            "朝向 {turn}"
        );
        assert_eq!(u32::from(stand.placed.turns), (4 - turn) % 4);
    }
    put(&mut rigs, &mut world, &registry, &models, AIR);
    assert!(rigs
        .stands(2, |_| Some(200), corner, |_, _| (Look::Idle, [0; 2]))
        .is_empty());
}

#[test]
fn motion_runs_only_while_the_machine_works() {
    let (registry, models, mut world, mill) = setup();
    let mut rigs = RigStands::default();
    put(&mut rigs, &mut world, &registry, &models, mill);
    let mut at = |ms, look| {
        rigs.stands(ms, |_| Some(200), corner, |_, _| (look, [0; 2]))[0]
            .placed
            .seconds
    };
    assert_eq!(at(1_000, Look::Run), 0.);
    assert_eq!(at(1_500, Look::Run), 0.5);
    assert_eq!(at(2_000, Look::Idle), 0.5, "停机停在原来的姿势");
    assert_eq!(at(9_000, Look::Idle), 0.5);
    assert_eq!(at(9_500, Look::Run), 1.0, "接着原来的姿势往下转");
}

#[test]
fn loading_and_unloading_a_chunk_brings_its_machines_and_takes_them_away() {
    let (registry, models, mut world, mill) = setup();
    world.set_block_with(HOME, mill, &registry);
    world.drain_events();
    let kinds = kinds_of(&registry, &models);
    let mut rigs = RigStands::default();
    rigs.note(&world, &kinds, &[WorldEvent::ChunkLoaded(HOME.chunk())]);
    assert_eq!(
        rigs.stands(1, |_| Some(200), corner, |_, _| (Look::Idle, [0; 2]))
            .len(),
        1
    );
    rigs.note(&world, &kinds, &[WorldEvent::ChunkUnloaded(HOME.chunk())]);
    assert!(rigs
        .stands(2, |_| Some(200), corner, |_, _| (Look::Idle, [0; 2]))
        .is_empty());
}
