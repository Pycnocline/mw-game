//! 监控探头：方块放下建站点，设置走统一的设置命令，断电与破坏告警。期望值手算。

use mw_factory_host::{FactoryState, FactoryView, SiteBinding};
use mw_mod_camera::{CameraModule, CAMERA_BLOCK, CAMERA_ID};
use mw_mod_factory::{FactoryOp, FactoryRead, FactoryStage, Kind};
use mw_runtime::action::Stage;
use mw_runtime::ModuleSet;
use mw_world::{BlockDef, BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const AT: BlockPos = BlockPos::new(3, 4, 3);

fn setup() -> (World, FactoryState) {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(BlockDef::solid(name, 0)).unwrap();
    }
    reg.register(BlockDef::solid(CAMERA_BLOCK, 0)).unwrap();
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
    (world, state)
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
fn power_loss_is_remembered_and_breaking_the_block_raises_one_alert() {
    let (mut world, mut state) = setup();
    state
        .camera_configure(AT, "camera:range=8,name=仓库")
        .unwrap();
    state.set_camera_power(AT, true).unwrap();
    assert!(state.camera_at(AT).unwrap().powered);
    state.set_camera_power(AT, false).unwrap();
    assert!(!state.camera_at(AT).unwrap().powered);
    assert!(state.take_camera_alerts().is_empty());
    // 拆掉方块：站点没了，告警带名称和视距，只发一次。
    world.set_block(AT, AIR);
    let mut chests = mw_mod_logistics::site::Containers::new(&Registry::new(), 64);
    let events = world.drain_events();
    state.on_events(&world, &events, &mut chests);
    let alerts = state.take_camera_alerts();
    assert_eq!(alerts.len(), 1);
    assert_eq!(
        (alerts[0].0, alerts[0].1.name.as_str(), alerts[0].1.range),
        (AT, "仓库", 8)
    );
    assert!(state.camera_at(AT).is_none());
    assert!(state.take_camera_alerts().is_empty());
}
