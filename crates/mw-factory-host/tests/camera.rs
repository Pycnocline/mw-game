//! 监控探头：方块放下建站点，设置走统一的设置命令，从电网取电，朝向换方块，破坏告警。期望值手算。

use mw_camera::status;
use mw_factory_host::{camera_volume, FactoryState, FactoryView, SiteBinding};
use mw_mod_camera::{CameraModule, CAMERA_BLOCK, CAMERA_ID};
use mw_mod_factory::{FactoryOp, FactoryRead, FactoryStage, Kind};
use mw_runtime::action::Stage;
use mw_runtime::ModuleSet;
use mw_world::{
    BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, StateKind, World, AIR,
};

const AT: BlockPos = BlockPos::new(3, 4, 3);

fn setup() -> (World, FactoryState) {
    let (world, state, _) = setup_with_blocks();
    (world, state)
}

fn setup_with_blocks() -> (World, FactoryState, Registry) {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(BlockDef::solid(name, 0)).unwrap();
    }
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    reg.register_stateful(BlockDef::solid(CAMERA_BLOCK, 0), StateKind::Facing6)
        .unwrap();
    let (items, recipes) = mw_content::default_items().unwrap();
    let mut state = FactoryState::open(&reg, items, &recipes, 1, None)
        .unwrap()
        .0;
    let mut modules = ModuleSet::new();
    modules.add(CameraModule);
    let binding = SiteBinding {
        block: CAMERA_BLOCK,
        target: CAMERA_ID,
        place_args: "",
    };
    state.install_sites(&modules, &[binding], &reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
    world.drain_events();
    world.set_block(AT, reg.lookup(CAMERA_BLOCK).unwrap());
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    let events = world.drain_events();
    state.on_events(&world, &events, &mut chests);
    (world, state, reg)
}

fn put(world: &mut World, state: &mut FactoryState, reg: &Registry, pos: BlockPos, block: BlockId) {
    world.set_block(pos, block);
    let mut chests = mw_mod_logistics::site::Containers::new(reg, 64);
    let events = world.drain_events();
    state.on_events(world, &events, &mut chests);
}

fn camera_variant(reg: &Registry, facing: u8) -> BlockId {
    reg.variant(reg.lookup(CAMERA_BLOCK).unwrap(), facing)
        .unwrap()
}

fn configure_stage(spec: &str) -> FactoryStage {
    let op = FactoryOp {
        kind: Kind::Configure,
        pos: [AT.x, AT.y, AT.z],
        item: spec.into(),
        n: 1,
    };
    let mut bytes = vec![1u8, 1, 0, 0, 0, op.kind.code()];
    for v in op.pos {
        bytes.extend(v.to_le_bytes());
    }
    bytes.extend((op.item.len() as u16).to_le_bytes());
    bytes.extend(op.item.as_bytes());
    bytes.extend(1u32.to_le_bytes());
    FactoryStage::decode(&bytes).unwrap()
}

#[test]
fn placing_the_block_creates_a_camera_with_defaults() {
    let (_, state) = setup();
    let v = state.camera_at(AT).expect("放下方块应建站点");
    assert_eq!((v.facing, v.range, v.powered), (0, 16, false));
    assert!(state.camera_at(BlockPos::new(0, 0, 0)).is_none());
}

#[test]
fn configure_goes_through_the_shared_command_path() {
    let (_, mut state) = setup();
    let spec = "camera:facing=2,range=32,name=东门";
    let view = FactoryView::new(&state, 0);
    assert!(view.configurable([AT.x, AT.y, AT.z], spec));
    assert!(
        !view.configurable([AT.x, AT.y, AT.z], "camera:range=12"),
        "视距只有三档"
    );
    assert!(
        !view.configurable([0, 0, 0], spec),
        "没有探头的格子不能设置"
    );
    assert_eq!(state.apply_stage(&configure_stage(spec)).unwrap(), vec![1]);
    let v = state.camera_at(AT).unwrap();
    assert_eq!((v.facing, v.range, v.name.as_str()), (2, 32, "东门"));
    assert!(state
        .apply_stage(&configure_stage("camera:facing=9"))
        .is_err());
}

#[test]
fn a_cable_from_a_fuelled_generator_powers_the_camera() {
    let (mut world, mut state, reg) = setup_with_blocks();
    let cable = AT.offset([1, 0, 0]);
    let generator = AT.offset([2, 0, 0]);
    state.advance(1000).unwrap();
    assert!(!state.camera_at(AT).unwrap().powered, "没接线没有电");
    for (pos, name) in [(cable, "base:cable"), (generator, "base:generator")] {
        let id = reg.lookup(name).unwrap();
        put(&mut world, &mut state, &reg, pos, id);
    }
    assert_eq!(state.industry.add_fuel(generator, "coal", 4), 4);
    state.advance(1000).unwrap();
    assert!(state.camera_at(AT).unwrap().powered);
    // 剪断线缆：下一段推进就断电，记下的是还有电的时刻（已走到 2000 毫秒）。
    put(&mut world, &mut state, &reg, cable, AIR);
    state.advance(1000).unwrap();
    let v = state.camera_at(AT).unwrap();
    assert_eq!((v.powered, v.last_on_ms), (false, 2000));
}

#[test]
fn facing_is_shown_by_the_block_variant() {
    let (mut world, mut state, reg) = setup_with_blocks();
    state.camera_configure(AT, "camera:facing=2").unwrap();
    let edits = state.take_block_edits(&world);
    assert_eq!(edits, vec![(AT, camera_variant(&reg, 2))]);
    put(&mut world, &mut state, &reg, AT, camera_variant(&reg, 2));
    assert_eq!(state.camera_at(AT).unwrap().facing, 2, "换变体不重建站点");
    assert!(state.take_camera_alerts().is_empty());
    assert!(state.rotate_camera(AT).unwrap());
    assert_eq!(state.camera_at(AT).unwrap().facing, 3);
    assert!(!state.rotate_camera(BlockPos::new(0, 0, 0)).unwrap());
    // 直接放下朝西的变体，站点的朝向就是西。
    let other = AT.offset([0, 2, 0]);
    put(&mut world, &mut state, &reg, other, camera_variant(&reg, 3));
    assert_eq!(state.camera_at(other).unwrap().facing, 3);
}

#[test]
fn breaking_the_block_raises_one_alert() {
    let (mut world, mut state, reg) = setup_with_blocks();
    state
        .camera_configure(AT, "camera:range=8,name=仓库")
        .unwrap();
    assert!(state.take_camera_alerts().is_empty());
    // 拆掉方块：站点没了，告警带名称和视距，只发一次。
    put(&mut world, &mut state, &reg, AT, AIR);
    let alerts = state.take_camera_alerts();
    assert_eq!(alerts.len(), 1);
    assert_eq!(
        (alerts[0].0, alerts[0].1.name.as_str(), alerts[0].1.range),
        (AT, "仓库", 8)
    );
    assert!(state.camera_at(AT).is_none());
    assert!(state.take_camera_alerts().is_empty());
}

#[test]
fn a_starved_machine_shows_as_missing_with_its_shortfall() {
    let (mut world, mut state, reg) = setup_with_blocks();
    let press = AT.offset([0, 0, -2]);
    put(
        &mut world,
        &mut state,
        &reg,
        press,
        reg.lookup("base:press").unwrap(),
    );
    state.advance(500).unwrap();
    let view = state.camera_at(AT).unwrap();
    let volume = camera_volume(AT, &view);
    let seen = |state: &FactoryState| state.camera_scene(&volume).machines;
    assert_eq!(seen(&state).len(), 1);
    assert_eq!(
        (seen(&state)[0].status, seen(&state)[0].shortfall),
        (status::IDLE, 0)
    );
    let recipe = state.industry.shop.recipes_at(press)[0].clone();
    let need = recipe.inputs[0].1;
    state
        .industry
        .with_machine(press, |m| m.set_order(recipe, 1, 0))
        .unwrap()
        .unwrap();
    state.advance(500).unwrap();
    let got = seen(&state)[0];
    assert_eq!((got.status, got.shortfall), (status::MISSING, need));
}

#[test]
fn the_single_player_entry_powers_the_camera_too() {
    let (mut world, mut state, reg) = setup_with_blocks();
    let generator = AT.offset([2, 0, 0]);
    for (pos, name) in [
        (AT.offset([1, 0, 0]), "base:cable"),
        (generator, "base:generator"),
    ] {
        put(&mut world, &mut state, &reg, pos, reg.lookup(name).unwrap());
    }
    assert_eq!(state.industry.add_fuel(generator, "coal", 4), 4);
    state.advance_scheduled(1000, None, |_| {}).unwrap();
    assert!(state.camera_at(AT).unwrap().powered);
}
