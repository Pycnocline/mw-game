//! 动作接线测试的共用夹具：一局无存档的游戏，玩家站在清出的小平台上。
#![allow(dead_code)]

use glam::Vec3;
use mw_items::{ItemId, ItemRegistry, ItemStack, PlayerInv};
use mw_play::{default_items, Action, ActionResult, Mode, Survival, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry, AIR};
use std::time::Duration;

pub fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

pub struct Rig {
    pub game: VoxelGame,
    pub items: ItemRegistry,
    pub inv: PlayerInv,
    /// 玩家脚下那一层的方块坐标。
    pub floor: BlockPos,
}

impl Rig {
    /// 玩家站在 `floor` 之上；平台是泥土，上方三格清空，其余不动。
    pub fn new(mode: Mode) -> Self {
        Self::open(None, mode)
    }

    /// 同 [`Self::new`]，`dir` 给定时存档到该目录。
    pub fn open(dir: Option<std::path::PathBuf>, mode: Mode) -> Self {
        let mut game = VoxelGame::open(dir, 2026, cfg()).unwrap();
        let (items, _) = default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut rig = Self {
            floor: BlockPos::new(0, 0, 0),
            game: VoxelGame::new(1, cfg()).unwrap(),
            items,
            inv,
        };
        std::mem::swap(&mut rig.game, &mut game);
        for _ in 0..300 {
            rig.frame(&FrameInput::default(), 0.016, mode);
            std::thread::sleep(Duration::from_millis(2));
        }
        let at = rig.game.player().body.pos;
        let floor = BlockPos::new(
            at.x.floor() as i32,
            at.y.floor() as i32 - 1,
            at.z.floor() as i32,
        );
        let dirt = rig.game.registry().lookup("base:dirt").unwrap();
        for dx in -3..=3 {
            for dz in -3..=3 {
                let p = floor.offset([dx, 0, dz]);
                rig.game.set_block(p, dirt).unwrap();
                for dy in 1..=3 {
                    rig.game.set_block(p.offset([0, dy, 0]), AIR).unwrap();
                }
            }
        }
        rig.game.player_mut().teleport(Vec3::new(
            floor.x as f32 + 0.5,
            floor.y as f32 + 1.0,
            floor.z as f32 + 0.5,
        ));
        rig.floor = floor;
        rig.run(0.2, 0.016, mode);
        rig
    }

    /// 打开已有存档，不动世界；`floor` 沿用上一局的平台位置。
    pub fn reopen(dir: std::path::PathBuf, floor: BlockPos) -> Self {
        let (items, _) = default_items().unwrap();
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut rig = Self {
            game: VoxelGame::open(Some(dir), 2026, cfg()).unwrap(),
            items,
            inv,
            floor,
        };
        for _ in 0..300 {
            rig.frame(&FrameInput::default(), 0.016, Mode::Survival);
            std::thread::sleep(Duration::from_millis(2));
        }
        rig
    }

    pub fn frame(&mut self, input: &FrameInput, dt: f32, mode: Mode) {
        let mut s = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode,
        };
        self.game.frame_with(input, dt, &mut s);
    }

    /// 以固定的帧长推进 `secs` 秒。
    pub fn run(&mut self, secs: f32, dt: f32, mode: Mode) {
        for _ in 0..(secs / dt).round() as usize {
            self.frame(&FrameInput::default(), dt, mode);
        }
    }

    pub fn id(&self, key: &str) -> ItemId {
        self.items.id(key).unwrap()
    }

    pub fn stack(&self, key: &str, n: u32) -> ItemStack {
        ItemStack::new(self.id(key), n)
    }

    pub fn block(&self, name: &str) -> mw_world::BlockId {
        self.game.registry().lookup(name).unwrap()
    }

    /// 背包里某物品的总件数（主背包与收纳包）。
    pub fn count(&self, key: &str) -> u32 {
        let id = self.id(key);
        self.inv.inv.count(id) + self.inv.pack.count(id)
    }

    /// 提交一条请求并推进一帧，返回这一条的结果。
    pub fn act(&mut self, action: Action, mode: Mode) -> ActionResult {
        self.game.queue_action(action);
        self.frame(&FrameInput::default(), 0.016, mode);
        let mut out = self.game.take_action_results();
        assert_eq!(out.len(), 1, "一条请求应当恰有一条结果");
        out.remove(0)
    }
}

/// 平台与箱子、背包、地上掉落的稳定摘要，用于对照不同帧率或存读档前后的状态。
pub fn digest(rig: &mut Rig, chest: Option<BlockPos>) -> String {
    let mut out = String::new();
    for dx in -3..=3 {
        for dz in -3..=3 {
            for dy in 0..=2 {
                let p = rig.floor.offset([dx, dy, dz]);
                out += &format!(
                    "{:?}={:?};",
                    [p.x, p.y, p.z],
                    rig.game.block(p).map(|b| b.0)
                );
            }
        }
    }
    let key = |s: &ItemStack| (rig.items.get(s.item).key.clone(), s.count, s.data.is_some());
    let slots = |inv: &mw_items::Inventory| slots_of(&rig.items, inv.slots());
    out += &format!(
        "inv={:?};pack={:?};cursor={:?};",
        slots(&rig.inv.inv),
        slots(&rig.inv.pack),
        rig.inv.cursor.0.as_ref().map(key)
    );
    if let Some(shared) = chest.and_then(|at| rig.game.chest_at(at)) {
        let c = shared.read().unwrap();
        out += &format!("chest={:?};", slots_of(&rig.items, c.slots()));
    }
    let mut drops: Vec<_> = rig.game.loose_items().map(|d| (d.item, d.count)).collect();
    drops.sort();
    out + &format!("drops={drops:?}")
}

fn slots_of(items: &ItemRegistry, slots: &[Option<ItemStack>]) -> Vec<Option<(String, u32, bool)>> {
    slots
        .iter()
        .map(|s| s.map(|s| (items.get(s.item).key.clone(), s.count, s.data.is_some())))
        .collect()
}
