//! 大环上的箱子、熔炉和工作台：站在环上放得下、打得开、熔炉照烧，存档重开还在，挖掉或拆环时东西不丢不多。
use glam::Vec3;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_play::{
    default_items, Action, ContainerOp, FrameOutput, Mode, RingPlan, Survival, VoxelGame,
};
use mw_player::{FrameInput, MoveInput};
use mw_space_store::SpaceKey;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::Path;

struct Site {
    game: VoxelGame,
    items: ItemRegistry,
    inv: PlayerInv,
    key: SpaceKey,
}

fn open(dir: &Path) -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap()
}

fn idle() -> FrameInput {
    FrameInput::default()
}

fn click() -> FrameInput {
    FrameInput {
        use_pressed: true,
        use_held: true,
        ..idle()
    }
}

impl Site {
    /// 站在一座慢慢转的石头环的环顶内侧，低头看着脚下。
    fn new(dir: &Path) -> Self {
        let _ = std::fs::remove_dir_all(dir);
        let (items, _) = default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut game = open(dir);
        let rock = game.registry().lookup("base:stone").unwrap();
        let shape = mw_ring::RingShape::legacy();
        let rated = shape.rated_period(mw_physics::UniformGravity::overworld().magnitude());
        let plan = RingPlan {
            center: [0.5, 400.0, 0.5],
            heading: 0.0,
            lap_seconds: rated,
            skin: [rock; 3],
        };
        let key = game.spawn_legacy_ring(&plan).unwrap();
        game.set_ring_vacuum(key, true).unwrap();
        game.return_to_ring_entrance(key).unwrap();
        let mut site = Self {
            game,
            items,
            inv,
            key,
        };
        site.run(&idle(), 30);
        assert_eq!(site.game.on_space().map(|s| s.0), Some(key));
        let down = FrameInput {
            mouse_delta: glam::Vec2::new(0.0, 1e5),
            ..idle()
        };
        site.run(&down, 1);
        site
    }

    fn run(&mut self, input: &FrameInput, frames: u32) -> FrameOutput {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        let mut out = self.game.frame_with(input, 1.0 / 60.0, &mut s);
        for _ in 1..frames {
            out = self.game.frame_with(input, 1.0 / 60.0, &mut s);
        }
        out
    }

    fn item(&self, name: &str) -> ItemId {
        self.items.id(name).unwrap()
    }

    /// 起跳，把手里的 `name` 垫在脚下，落在它上面。返回放在哪一格。
    fn stand_on(&mut self, name: &str) -> BlockPos {
        let item = self.item(name);
        self.inv.inv.set(0, Some(ItemStack::new(item, 1)));
        let feet = self.game.on_space().unwrap().1;
        let at = [feet.x, feet.y + 0.1, feet.z].map(|v| v.floor() as i32);
        let at = BlockPos::new(at[0], at[1], at[2]);
        let jump = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        let put = FrameInput {
            movement: jump,
            ..click()
        };
        self.run(
            &FrameInput {
                movement: jump,
                ..idle()
            },
            1,
        );
        for _ in 0..60 {
            self.run(&put, 1);
            if self.game.space_block(self.key, at) != Some(AIR) {
                break;
            }
        }
        let name = format!("base:{name}");
        let want = self.game.registry().lookup(&name);
        assert_eq!(self.game.space_block(self.key, at), want, "没放上 {name}");
        assert_eq!(self.inv.inv.count(item), 0, "没扣 {name}");
        for _ in 0..180 {
            self.run(&idle(), 1);
            if self.game.player().body.on_ground {
                break;
            }
        }
        // 旋转环起跳受科里奥利偏转可能落在方块边缘，沿甲板挪回方块正中后再低头操作。
        self.aim_at(at);
        at
    }

    fn aim_at(&mut self, at: BlockPos) {
        let want_x = at.x as f32 + 0.5;
        for _ in 0..90 {
            let Some((_, feet)) = self.game.on_space() else {
                break;
            };
            let dx = want_x - feet.x;
            if dx.abs() < 0.12 {
                break;
            }
            let move_in = FrameInput {
                movement: MoveInput {
                    right: dx.signum() * 0.5,
                    ..MoveInput::default()
                },
                ..idle()
            };
            self.run(&move_in, 1);
        }
        let down = FrameInput {
            mouse_delta: glam::Vec2::new(0.0, 1e5),
            ..idle()
        };
        self.run(&down, 15);
    }

    fn dig(&mut self, at: BlockPos) {
        let dig = FrameInput {
            attack_held: true,
            ..idle()
        };
        for _ in 0..1200 {
            self.run(&dig, 1);
            if self.game.space_block(self.key, at) == Some(AIR) {
                self.run(&idle(), 60);
                return;
            }
        }
        panic!("没有挖掉");
    }

    fn take(&mut self, at: BlockPos, count: u32) -> bool {
        self.game.queue_action(Action::Container {
            pos: [at.x, at.y, at.z],
            op: ContainerOp {
                kind: 0,
                slot: 0,
                count,
            },
        });
        self.run(&idle(), 1);
        self.game.take_action_results()[0].outcome.is_ok()
    }

    fn fill(&mut self, at: BlockPos, stack: ItemStack) {
        let chest = self.game.chest_at(at).unwrap();
        chest.write().unwrap().set_slot(0, Some(stack));
    }

    fn first(&mut self, at: BlockPos) -> Option<ItemStack> {
        let chest = self.game.chest_at(at)?;
        let chest = chest.read().unwrap();
        chest.slots()[0]
    }

    /// 身上和掉在地上的一共几件。
    fn held(&self, item: ItemId) -> u32 {
        let same = self.game.loose_items().filter(|d| d.item == item.0);
        self.inv.inv.count(item) + same.map(|d| d.count).sum::<u32>()
    }
}

#[test]
fn containers_on_the_ring_open_burn_save_and_give_back() {
    let dir = std::env::temp_dir().join(format!("mw-ring-cargo-{}", std::process::id()));
    let mut y = Site::new(&dir);
    let (cobble, plank) = (y.item("cobble"), y.item("plank"));

    let home = y.stand_on("chest");
    let at = y.run(&click(), 1).chest.expect("箱子窗口打开");
    assert!(y.game.window_block(at).is_some());
    y.fill(at, ItemStack::new(plank, 40));
    assert!(y.take(at, 15), "站在环上取得出来");
    assert_eq!(y.first(at), Some(ItemStack::new(plank, 25)));
    assert_eq!(y.held(plank), 15);

    // 存档重开，还站在箱子上，东西也在。
    y.game.save().unwrap();
    let Site {
        game,
        items,
        inv,
        key,
    } = y;
    drop(game);
    let game = open(&dir);
    let mut y = Site {
        game,
        items,
        inv,
        key,
    };
    y.run(&idle(), 60);
    y.aim_at(home);
    assert_eq!(y.run(&click(), 1).chest, Some(at), "读档后还能打开");
    assert_eq!(y.first(at), Some(ItemStack::new(plank, 25)));

    // 挖掉箱子，里面的全到手，一件不多一件不少。
    y.dig(home);
    assert_eq!(y.held(plank), 40);
    assert!(y.game.chest_at(at).is_none());
    assert_eq!(y.held(y.item("chest")), 1);

    // 熔炉照烧。
    let down = FrameInput {
        mouse_delta: glam::Vec2::new(0.0, 1e5),
        ..idle()
    };
    y.run(&down, 1);
    let home = y.stand_on("furnace");
    let fire = y.run(&click(), 1).furnace.expect("熔炉窗口打开");
    {
        let f = y.game.furnace_at(fire).unwrap();
        let mut f = f.write().unwrap();
        f.set_slot(0, Some(ItemStack::new(cobble, 3)), 64);
        f.set_slot(2, Some(ItemStack::new(plank, 10)), 64);
    }
    y.run(&idle(), 60 * 40);
    let made = y.game.furnace_at(fire).unwrap().read().unwrap().output;
    let made = made.unwrap();
    assert_eq!(made.count, 3);
    y.dig(home);
    assert_eq!(y.held(made.item), 3);

    y.run(&down, 1);
    y.stand_on("workbench");
    assert!(y.run(&click(), 1).bench, "工作台打得开");
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn removing_the_ring_returns_what_its_chests_held() {
    let dir = std::env::temp_dir().join(format!("mw-ring-strays-{}", std::process::id()));
    let mut y = Site::new(&dir);
    let plank = y.item("plank");
    y.stand_on("chest");
    let at = y.run(&click(), 1).chest.expect("箱子窗口打开");
    y.fill(at, ItemStack::new(plank, 40));
    // 走远了够不着。
    y.game.teleport(Vec3::new(0.5, 300.0, 0.5));
    y.run(&idle(), 1);
    assert!(!y.take(at, 1));
    assert_eq!(y.game.clear_rings(), 1);
    y.run(&idle(), 3);
    assert_eq!(y.held(plank), 40);
    assert!(y.game.chest_at(at).is_none());
    drop(y);
    let _ = std::fs::remove_dir_all(&dir);
}
