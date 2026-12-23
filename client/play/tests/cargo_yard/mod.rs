//! 载具载货测试的场地：一辆放着箱子、熔炉和工作台的车，以及玩家的动作。
use glam::Vec3;
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{default_items, FrameOutput, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_space_store::SpaceKey;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::path::Path;

pub const FLOOR: i32 = 180;
pub const CORE: BlockPos = BlockPos::new(0, FLOOR + 2, 10);
pub const CHEST: [i32; 3] = [1, 1, 0];
pub const FIRE: [i32; 3] = [-1, 1, 0];
pub const BENCH: [i32; 3] = [0, 1, -2];

pub struct Yard {
    pub game: VoxelGame,
    pub items: ItemRegistry,
    pub inv: PlayerInv,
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

impl Yard {
    pub fn open(dir: &Path, inv: Option<PlayerInv>, feet: Vec3) -> Self {
        let cfg = StreamConfig {
            radius_h: 3,
            radius_v: 1,
            threads: 2,
            ..StreamConfig::default()
        };
        let (items, _) = default_items().unwrap();
        let mut fresh = PlayerInv::new();
        fresh.sync(&items);
        let mut y = Self {
            game: VoxelGame::open(Some(dir.to_path_buf()), 2026, cfg).unwrap(),
            items,
            inv: inv.unwrap_or(fresh),
        };
        y.fly(true);
        y.game.player_mut().teleport(feet.as_dvec3());
        let ready = |g: &VoxelGame| {
            let around = [-16, 0, 20];
            let on = |x, z| g.block(BlockPos::new(x, FLOOR, z)).is_some();
            around.iter().all(|&x| around.iter().all(|&z| on(x, z)))
        };
        for _ in 0..1_000 {
            y.run(&idle(), 1);
            if ready(&y.game) {
                return y;
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        panic!("区块没有载入");
    }

    pub fn fly(&mut self, on: bool) {
        let body = &mut self.game.player_mut().body;
        (body.can_fly, body.flying) = (on, on);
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

    pub fn set(&mut self, at: BlockPos, name: &str) {
        let id = self.game.registry().lookup(name).unwrap();
        self.game.set_block(at, id);
    }

    /// 五乘五的车，甲板上放着箱子、熔炉和工作台。
    pub fn build(&mut self) {
        for x in -20..20 {
            for z in -20..20 {
                self.set(BlockPos::new(x, FLOOR, z), "base:stone");
            }
        }
        for x in -2i32..=2 {
            for z in -2i32..=2 {
                self.set(CORE.offset([x, 0, z]), "base:planks");
                if (x.abs(), z.abs()) == (2, 2) {
                    self.set(CORE.offset([x, -1, z]), "base:vehicle_wheel");
                }
            }
        }
        self.set(CORE, "base:vehicle_core");
        self.set(CORE.offset([1, 0, 0]), "base:vehicle_engine");
        self.set(CORE.offset(CHEST), "base:chest");
        self.set(CORE.offset(FIRE), "base:furnace");
        self.set(CORE.offset(BENCH), "base:workbench");
    }

    pub fn item(&self, name: &str) -> mw_items::ItemId {
        self.items.id(name).unwrap()
    }

    /// 从世界坐标 `eye` 看向载具上一格的中心，右键。
    pub fn use_cell(&mut self, key: SpaceKey, cell: [i32; 3]) -> FrameOutput {
        self.aim(key, cell);
        self.run(&click(), 1)
    }

    pub fn aim(&mut self, key: SpaceKey, cell: [i32; 3]) {
        let pose = self.game.vehicle_pose(key).unwrap();
        let mid = pose.point_out(cell.map(|v| f64::from(v) + 0.5));
        let eye = self.game.player().camera().eye.as_vec3();
        let way = (Vec3::from(mid.map(|v| v as f32)) - eye).normalize();
        let look = &mut self.game.player_mut().look;
        look.pitch = way.y.asin();
        look.yaw = way.x.atan2(-way.z);
    }

    pub fn chest(&mut self, at: BlockPos) -> Vec<Option<ItemStack>> {
        let c = self.game.chest_at(at).unwrap();
        let c = c.read().unwrap();
        c.slots().to_vec()
    }

    /// 站在甲板上挖掉载具的一格。站着时视角按格子坐标算。
    pub fn dig(&mut self, key: SpaceKey, cell: [i32; 3]) {
        let feet = self.game.on_space().unwrap().1;
        let eye = feet.as_vec3() + Vec3::Y * mw_player::PlayerConfig::default().eye_height;
        let way = (Vec3::from(cell.map(|v| v as f32 + 0.5)) - eye).normalize();
        let look = &mut self.game.player_mut().look;
        look.pitch = way.y.asin();
        look.yaw = way.x.atan2(-way.z);
        let dig = FrameInput {
            attack_held: true,
            ..idle()
        };
        let at = BlockPos::new(cell[0], cell[1], cell[2]);
        for _ in 0..900 {
            self.run(&dig, 1);
            if self.game.space_block(key, at) == Some(AIR) {
                return;
            }
        }
        panic!("没有挖掉");
    }

    pub fn loose(&self, item: mw_items::ItemId) -> u32 {
        let same = self.game.loose_items().filter(|d| d.item == item.0);
        same.map(|d| d.count).sum()
    }

    /// 地上所有箱子里的件数。
    pub fn stored(&mut self, item: mw_items::ItemId) -> u32 {
        let chest = self.game.registry().lookup("base:chest");
        let mut sum = 0;
        for x in -20..20 {
            for z in -20..20 {
                for y in 1..12 {
                    let at = BlockPos::new(x, FLOOR + y, z);
                    if self.game.block(at) == chest {
                        let c = self.game.chest_at(at).unwrap();
                        sum += c.read().unwrap().count_of(item.0);
                    }
                }
            }
        }
        sum
    }

    /// 飞在车尾上方，够得着甲板。
    pub fn hover(&mut self, key: SpaceKey) {
        let pose = self.game.vehicle_pose(key).unwrap();
        let at = pose.point_out([0.5, 2.5, 1.5]).map(|v| v as f32);
        self.fly(true);
        self.game.player_mut().teleport(Vec3::from(at));
        self.run(&idle(), 2);
    }
}

/// 五乘五的空甲板，四个轮子。
pub fn bare(y: &mut Yard) {
    y.build();
    for at in [CHEST, FIRE, BENCH] {
        y.set(CORE.offset(at), "base:air");
    }
    y.run(&idle(), 2);
}

/// 停稳了再放回地面。
pub fn park(y: &mut Yard, key: SpaceKey) -> BlockPos {
    for _ in 0..600 {
        if let Ok(core) = y.game.park_vehicle(key) {
            return core;
        }
        y.run(&idle(), 1);
    }
    panic!("停不下来：{:?}", y.game.park_vehicle(key));
}
