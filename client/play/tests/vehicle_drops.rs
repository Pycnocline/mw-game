//! 单机载具掉落物脱离与停车迁出回归测试。

mod kit;
use glam::Vec3;
use kit::open_wide as open;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_mod_drops::{DropLocation, DEFAULT_DIM};
use mw_play::{default_items, Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::PathBuf;

const DT: f32 = 1.0 / 60.0;
const FLOOR: i32 = 180;

fn run(game: &mut VoxelGame, s: &mut Survival, input: &FrameInput, frames: u32) {
    for _ in 0..frames {
        let _ = game.frame_with(input, DT, s);
    }
}

fn load(game: &mut VoxelGame, s: &mut Survival) {
    for _ in 0..500 {
        run(game, s, &FrameInput::default(), 1);
        let ready = [-30, 0, 30].iter().all(|&x| {
            [-30, 0, 30]
                .iter()
                .all(|&z| game.block(BlockPos::new(x, FLOOR, z)).is_some())
        });
        if ready {
            return;
        }
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    panic!("区块没有载入");
}

fn build_vehicle(game: &mut VoxelGame, core: BlockPos) {
    let id = |n: &str| game.registry().lookup(n).unwrap();
    let [planks, wheel, engine, middle] = [
        "base:planks",
        "base:vehicle_wheel",
        "base:vehicle_engine",
        "base:vehicle_core",
    ]
    .map(id);
    let middle = game.registry().variant(middle, 2).unwrap();
    for x in -2i32..=2 {
        for z in -2i32..=2 {
            let b = match (x.abs(), z.abs()) {
                (0, 0) => middle,
                (1, 0) => engine,
                _ => planks,
            };
            game.set_block(core.offset([x, 0, z]), b);
            if (x.abs(), z.abs()) == (2, 2) {
                game.set_block(core.offset([x, -1, z]), wheel);
            }
        }
    }
}

struct Rig {
    dir: PathBuf,
    items: ItemRegistry,
    inv: PlayerInv,
    game: VoxelGame,
    key: SpaceKey,
}

impl Rig {
    fn open(tag: &str, hole: Option<[i32; 3]>) -> Self {
        let dir = std::env::temp_dir().join(format!("mw-veh-drop-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (items, _) = default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut s = Survival {
            inv: &mut inv,
            items: &items,
            mode: Mode::Survival,
        };
        let mut game = open(&dir);
        let body = &mut game.player_mut().body;
        body.can_fly = true;
        body.flying = true;
        game.player_mut()
            .teleport(Vec3::new(0.5, FLOOR as f32 + 1.0, 0.5));
        load(&mut game, &mut s);
        let stone = game.registry().lookup("base:stone").unwrap();
        for x in -40..40 {
            for z in -40..40 {
                game.set_block(BlockPos::new(x, FLOOR, z), stone);
            }
        }
        let core = BlockPos::new(0, FLOOR + 2, 10);
        build_vehicle(&mut game, core);
        if let Some(off) = hole {
            game.set_block(core.offset(off), AIR);
        }
        let body = &mut game.player_mut().body;
        body.flying = false;
        body.can_fly = false;
        game.player_mut()
            .teleport(Vec3::new(0.5, FLOOR as f32 + 3.0, 12.5));
        let look = &mut game.player_mut().look;
        look.yaw = 0.0;
        look.pitch = -0.6;
        let click = FrameInput {
            use_pressed: true,
            use_held: true,
            ..FrameInput::default()
        };
        run(&mut game, &mut s, &click, 1);
        let key = game.driving().expect("右键核心就坐上去");
        assert_eq!(game.block(core), Some(AIR));
        Self {
            dir,
            items,
            inv,
            game,
            key,
        }
    }

    fn item(&self, name: &str) -> ItemId {
        self.items.id(name).unwrap()
    }

    fn step(&mut self, input: &FrameInput, frames: u32) {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        run(&mut self.game, &mut s, input, frames);
    }

    fn drop_at(&mut self, loc: &DropLocation, pos: [f32; 3], name: &str, count: u32) {
        let item = self.item(name);
        self.game
            .drop_item_in(loc.clone(), pos, ItemStack::new(item, count), 64, 0.0);
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn assert_on_ground(y: f32) {
    let want = FLOOR as f32 + 1.125;
    assert!((y - want).abs() < 0.25, "应落在真实地面 {want}，实际 y={y}");
}

#[test]
fn drop_thrown_off_vehicle_exits_to_overworld_and_lands_on_ground() {
    let mut rig = Rig::open("exit", None);
    let drive = FrameInput {
        movement: MoveInput {
            forward: 1.0,
            ..MoveInput::default()
        },
        ..FrameInput::default()
    };
    rig.step(&drive, 20);
    let loc = DropLocation::in_space(DEFAULT_DIM, rig.key.0);
    let plank = rig.item("plank");
    rig.game.throw_stack_in(
        loc.clone(),
        Vec3::new(1.5, 2.0, 0.5),
        Vec3::new(1.0, 0.0, 0.0),
        ItemStack::new(plank, 3),
    );
    let overworld = DropLocation::overworld();
    assert_eq!(rig.game.loose_items_in(&loc).count(), 1);
    assert_eq!(rig.game.loose_items_in(&overworld).count(), 0);
    rig.step(&FrameInput::default(), 90);
    assert_eq!(rig.game.loose_items_in(&loc).count(), 0);
    let fallen: Vec<_> = rig.game.loose_items_in(&overworld).collect();
    assert_eq!(fallen.len(), 1);
    assert_eq!(fallen[0].count, 3);
    assert_on_ground(fallen[0].pos[1]);
}

#[test]
fn parking_vehicle_evacuates_all_drops_to_overworld_without_loss() {
    let mut rig = Rig::open("park", None);
    rig.step(&FrameInput::default(), 60);
    let loc = DropLocation::in_space(DEFAULT_DIM, rig.key.0);
    let pose = rig.game.vehicle_pose(rig.key).unwrap();
    rig.drop_at(&loc, [0.5, 1.5, 0.5], "plank", 4);
    rig.drop_at(&loc, [-0.5, 1.5, -0.5], "stone", 7);
    assert_eq!(rig.game.loose_items_in(&loc).count(), 2);

    rig.game.leave_vehicle();
    rig.game.park_vehicle(rig.key).expect("停车放回世界");
    assert_eq!(rig.game.loose_items_in(&loc).count(), 0);
    let overworld = DropLocation::overworld();
    let out: Vec<_> = rig.game.loose_items_in(&overworld).collect();
    assert_eq!(out.len(), 2);
    assert_eq!(out.iter().map(|d| d.count).sum::<u32>(), 11);
    for d in &out {
        assert!((d.pos[1] - (pose.at[1] as f32 + 1.5)).abs() < 0.2);
    }

    rig.step(&FrameInput::default(), 30);
    let first = rig.game.loose_items_in(&overworld).next().map(|d| d.pos);
    if let Some(p) = first {
        rig.game
            .player_mut()
            .teleport(Vec3::new(p[0], FLOOR as f32 + 1.0, p[2]));
    }
    for _ in 0..30 {
        rig.step(&FrameInput::default(), 1);
    }
    let remaining: u32 = rig.game.loose_items_in(&overworld).map(|d| d.count).sum();
    let carried: u32 = rig.inv.inv.slots().iter().flatten().map(|s| s.count).sum();
    assert_eq!(remaining + carried, 11);
}

#[test]
fn drop_falling_through_floor_hole_exits_to_overworld_and_lands_on_ground() {
    let mut rig = Rig::open("hole", Some([0, 0, 2]));
    let loc = DropLocation::in_space(DEFAULT_DIM, rig.key.0);
    rig.drop_at(&loc, [0.5, 0.5, 2.5], "plank", 2);
    rig.step(&FrameInput::default(), 90);
    assert_eq!(rig.game.loose_items_in(&loc).count(), 0);
    let overworld = DropLocation::overworld();
    let out: Vec<_> = rig.game.loose_items_in(&overworld).collect();
    assert_eq!(out.len(), 1);
    assert_eq!(out[0].count, 2);
    assert_on_ground(out[0].pos[1]);
}

#[test]
fn orphaned_space_drop_evacuates_back_to_overworld() {
    let mut rig = Rig::open("orphan", None);
    let ghost = DropLocation::in_space(DEFAULT_DIM, 999);
    rig.drop_at(&ghost, [0.5, FLOOR as f32 + 3.0, 0.5], "plank", 5);
    assert_eq!(rig.game.loose_items_in(&ghost).count(), 1);
    rig.step(&FrameInput::default(), 40);
    assert_eq!(rig.game.loose_items_in(&ghost).count(), 0);
    let overworld = DropLocation::overworld();
    let out: Vec<_> = rig.game.loose_items_in(&overworld).collect();
    assert_eq!(out.iter().map(|d| d.count).sum::<u32>(), 5);
    assert_on_ground(out[0].pos[1]);
}
