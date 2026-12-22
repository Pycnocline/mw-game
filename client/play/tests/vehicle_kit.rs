//! “整车”物品：右键空地放下，坐上去就能开；放不下时物品还在手里。
use glam::Vec3;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{default_items, spaces::PRESETS, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockId, BlockPos, BlockRegistry};

const DT: f32 = 1.0 / 60.0;
/// 场地在高空，周围没有别的方块。
const FLOOR: i32 = 180;

fn run(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, frames: u32) -> Vec<String> {
    (0..frames)
        .flat_map(|_| game.frame_with(input, DT, s).notices)
        .collect()
}

fn hands(items: &ItemRegistry) -> PlayerInv {
    let mut inv = PlayerInv::new();
    inv.sync(items);
    inv
}

fn body<'a>(inv: &'a mut PlayerInv, items: &'a ItemRegistry) -> Survival<'a> {
    Survival {
        inv,
        items,
        mode: Mode::Survival,
    }
}

fn stage(size: i32) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 4,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    let mut game = VoxelGame::open(None, 2026, cfg).unwrap();
    let (items, _) = default_items().unwrap();
    let mut inv = hands(&items);
    let mut s = body(&mut inv, &items);
    let ready = |g: &VoxelGame| {
        let mut at = [-size, 0, size].into_iter();
        at.all(|x| {
            [-size, 0, size]
                .iter()
                .all(|z| g.block(BlockPos::new(x, FLOOR, *z)).is_some())
        })
    };
    for _ in 0..800 {
        run(&mut game, &mut s, &FrameInput::default(), 1);
        game.player_mut()
            .teleport(Vec3::new(0.5, FLOOR as f32 + 1.0, 0.5));
        if ready(&game) {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    assert!(ready(&game), "区块没有载入");
    let stone = game.registry().lookup("base:stone").unwrap();
    for x in -size..=size {
        for z in -size..=size {
            game.set_block(BlockPos::new(x, FLOOR, z), stone);
        }
    }
    game
}

/// 低头看着北边两格外的地面，手里拿着 `what` 右键一次。
fn use_kit(game: &mut VoxelGame, what: &str, wall: Option<BlockId>) -> (Vec<String>, bool) {
    let (items, _) = default_items().unwrap();
    let mut inv = hands(&items);
    let kit = items.id(&mw_vehicle_plan::item_of(what)).unwrap();
    inv.inv.set(0, Some(ItemStack::new(kit, 1)));
    let mut s = body(&mut inv, &items);
    if let Some(wall) = wall {
        for h in 1..12 {
            game.set_block(BlockPos::new(0, FLOOR + h, -6), wall);
        }
    }
    let down = FrameInput {
        use_pressed: true,
        use_held: true,
        ..FrameInput::default()
    };
    game.player_mut().look.yaw = 0.0;
    game.player_mut().look.pitch = -0.7;
    let notes = run(game, &mut s, &down, 1);
    let left = s.inv.held().is_some();
    (notes, left)
}

#[test]
fn a_kit_becomes_a_car_you_can_drive() {
    let mut game = stage(30);
    let (notes, left) = use_kit(&mut game, "truck", None);
    assert_eq!(notes, Vec::<String>::new());
    assert!(!left, "放下以后该扣掉一件");
    let [key] = game.vehicles()[..] else {
        panic!("没有放下")
    };
    let (items, _) = default_items().unwrap();
    let mut inv = hands(&items);
    let mut s = body(&mut inv, &items);
    run(&mut game, &mut s, &FrameInput::default(), 60);
    let start = game.vehicle_pose(key).unwrap();
    assert!(
        (0.0..1.2).contains(&(start.at[1] - f64::from(FLOOR + 3))),
        "{start:?}"
    );
    assert!(game.drive_vehicle(key));
    let go = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    run(&mut game, &mut s, &go, 90);
    let now = game.vehicle_pose(key).unwrap();
    assert!(now.at[2] < start.at[2] - 2.0, "没往前开：{:?}", now.at);
}

#[test]
fn a_blocked_kit_stays_in_hand() {
    let mut game = stage(20);
    let stone = game.registry().lookup("base:stone");
    let (notes, left) = use_kit(&mut game, "car", stone);
    assert_eq!(notes.len(), 1, "{notes:?}");
    assert!(left);
    assert!(game.vehicles().is_empty());
}

/// 每种整车都有物品，图纸里的方块都能装进载具。
#[test]
fn every_plan_has_an_item_and_deploys() {
    let mut game = stage(30);
    let (items, _) = default_items().unwrap();
    for (i, id) in PRESETS.into_iter().enumerate() {
        assert!(items.id(&mw_vehicle_plan::item_of(id)).is_some(), "{id}");
        let at = BlockPos::new(0, FLOOR + 1 + 25 * i as i32, 14);
        let made = game.deploy_vehicle(id, at, Default::default());
        match made {
            Ok(_) => {}
            Err(e) => assert!(e.contains("加载"), "{id}：{e}"),
        }
    }
    assert!(!game.vehicles().is_empty());
}

/// 完整内容下，发动机等到蒸汽时代，机翼等到电气时代；没有高级部件的图纸不用提前等。
#[test]
fn parts_wait_for_their_era() {
    let (items, recipes) = default_items().unwrap();
    let uses = |part: &str| -> Vec<&str> {
        let id = items.id(part).unwrap();
        let mut made = recipes.all().iter().filter(|r| r.output.item == id);
        let r = made.next().expect("有配方");
        assert!(made.next().is_none(), "{part} 不止一条配方");
        r.ingredients()
            .iter()
            .map(|i| items.get(i.item).key.as_str())
            .collect()
    };
    for (part, metal) in [
        ("vehicle_engine", "plate_steel"),
        ("vehicle_burner", "plate_brass"),
        ("vehicle_wing", "plate_aluminum"),
        ("vehicle_rotor", "plate_aluminum"),
        ("vehicle_gyro", "gear_aluminum"),
    ] {
        assert!(uses(part).contains(&metal), "{part}");
    }
    for id in ["car", "truck", "digger", "boat", "airship"] {
        let parts = mw_vehicle_plan::plan(id).unwrap().parts();
        for late in ["wing", "rotor", "gyro"] {
            let name = format!("base:vehicle_{late}");
            assert!(!parts.contains_key(name.as_str()), "{id} 用了 {late}");
        }
    }
}
