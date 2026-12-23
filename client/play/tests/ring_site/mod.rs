//! 站在大环上做事的场地：生存模式，低头看着脚下，起跳时把东西垫在脚下。
use crate::kit::open_seeded as open;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_play::{
    default_items, Action, ContainerOp, FrameOutput, Mode, RingPlan, Survival, VoxelGame,
};
use mw_player::{FrameInput, MoveInput};
use mw_space_store::SpaceKey;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::Path;

pub struct Site {
    pub game: VoxelGame,
    pub items: ItemRegistry,
    pub inv: PlayerInv,
    pub key: SpaceKey,
}

pub fn idle() -> FrameInput {
    FrameInput::default()
}

pub fn click() -> FrameInput {
    FrameInput {
        use_pressed: true,
        use_held: true,
        ..idle()
    }
}

impl Site {
    /// 站在一座石头大环的环顶内侧，低头看着脚下。
    pub fn new(dir: &Path) -> Self {
        let _ = std::fs::remove_dir_all(dir);
        let (items, _) = default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut game = open(dir);
        let rock = game.registry().lookup("base:stone").unwrap();
        let plan = RingPlan {
            center: [0.5, 1000.0, 0.5],
            heading: 0.0,
            // 这么转，环面的重力和地面差不多。
            lap_seconds: 36.0,
            skin: [rock; 3],
        };
        let key = game.spawn_ring(&plan).unwrap();
        // 不受行星重力，环顶和环底一样站得住。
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

    pub fn run(&mut self, input: &FrameInput, frames: u32) -> FrameOutput {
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

    pub fn item(&self, name: &str) -> ItemId {
        self.items.id(name).unwrap()
    }

    /// 起跳，把手里的 `name` 垫在脚下，落在它上面。返回放在哪一格。
    pub fn stand_on(&mut self, name: &str) -> BlockPos {
        let item = self.item(name);
        self.inv.inv.set(0, Some(ItemStack::new(item, 1)));
        let had = self.inv.inv.count(item);
        let feet = self.game.on_space().unwrap().1;
        let at = [feet.x, feet.y + 0.1, feet.z].map(|v| v.floor() as i32);
        let at = BlockPos::new(at[0], at[1], at[2]);
        let jump = MoveInput {
            jump: true,
            ..MoveInput::default()
        };
        // 脚下可能是能打开的东西，按住潜行键才是放置。
        let put = FrameInput {
            movement: MoveInput {
                sneak: true,
                ..jump
            },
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
        let blocks = self.game.registry();
        let first = blocks.lookup(&name).unwrap();
        // 机器会朝着人放，编号是朝北那种加上朝向。
        let turns = blocks.state(first).map_or(1, |s| s.kind.variants());
        let kind = first.0..first.0 + u32::from(turns);
        let put = self.game.space_block(self.key, at).unwrap();
        assert!(kind.contains(&put.0), "没放上 {name}：{put:?}");
        assert_eq!(self.inv.inv.count(item) + 1, had, "没扣 {name}");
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

    pub fn aim_at(&mut self, at: BlockPos) {
        let want_x = at.x as f32 + 0.5;
        for _ in 0..90 {
            let Some((_, feet)) = self.game.on_space() else {
                break;
            };
            let dx = want_x - feet.x as f32;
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

    pub fn dig(&mut self, at: BlockPos) {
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

    pub fn take(&mut self, at: BlockPos, count: u32) -> bool {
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

    pub fn fill(&mut self, at: BlockPos, stack: ItemStack) {
        let chest = self.game.chest_at(at).unwrap();
        chest.write().unwrap().set_slot(0, Some(stack));
    }

    pub fn first(&mut self, at: BlockPos) -> Option<ItemStack> {
        let chest = self.game.chest_at(at)?;
        let chest = chest.read().unwrap();
        chest.slots()[0]
    }

    /// 身上和掉在地上的一共几件。
    pub fn held(&self, item: ItemId) -> u32 {
        let same = self.game.loose_items().filter(|d| d.item == item.0);
        self.inv.inv.count(item) + same.map(|d| d.count).sum::<u32>()
    }

    /// 存档，关掉，再打开。
    pub fn reopen(mut self, dir: &Path) -> Self {
        self.game.save().unwrap();
        let Self {
            game,
            items,
            inv,
            key,
        } = self;
        drop(game);
        let mut site = Self {
            game: open(dir),
            items,
            inv,
            key,
        };
        site.run(&idle(), 60);
        site
    }
}
