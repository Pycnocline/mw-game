//! 一边的游戏加背包。脚本只通过这里动手和观察，两种宿主的差别都收在里面。

use crate::hosted::Hosted;
use glam::{Vec2, Vec3};
use mw_items::{ItemRegistry, ItemStack, PlayerInv};
use mw_play::{Mode, Survival, VoxelGame};
use mw_player::{FrameInput, MoveInput};
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};
use std::{path::PathBuf, sync::Arc, time::Duration, time::Instant};

pub const SEED: i64 = 123;
const DT: f32 = 0.05;

/// 脚本记下的观察，按顺序比较。
pub type Seen = Vec<(String, String)>;

pub fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 2,
        threads: 2,
        ..Default::default()
    }
}

pub struct Side {
    game: VoxelGame,
    items: Arc<ItemRegistry>,
    inv: PlayerInv,
    net: Option<Hosted>,
    eye: Vec3,
    /// 出生点脚下那块地面上方的一格，场地按它定位。
    origin: [i32; 3],
    pub seen: Seen,
}

impl Side {
    pub fn single(dir: PathBuf) -> Self {
        let origin = origin(&dir);
        let game = VoxelGame::open(Some(dir), SEED, cfg()).unwrap();
        Self::ready(game, None, origin)
    }

    pub fn hosted(dir: PathBuf) -> Self {
        let origin = origin(&dir);
        let (net, game) = Hosted::open(&dir);
        Self::ready(game, Some(net), origin)
    }

    /// 等人落稳，再在脚边搭一块 5×5 的石头台面，上面三层清空。
    fn ready(game: VoxelGame, net: Option<Hosted>, origin: [i32; 3]) -> Self {
        let items = game.shared_catalog().0;
        let mut inv = PlayerInv::new();
        inv.sync(&items);
        let mut side = Self {
            game,
            items,
            inv,
            net,
            eye: Vec3::ZERO,
            origin,
            seen: Vec::new(),
        };
        side.until("区块到齐", |s| {
            (-2..=2).all(|dx| {
                (-2..=2).all(|dz| (-2..3).all(|dy| s.game.block(s.at(dx, dy, dz)).is_some()))
            })
        });
        for dx in -2..=2 {
            for dz in -2..=2 {
                for dy in 0..3 {
                    side.set([dx, dy, dz], "base:air");
                }
                side.set([dx, -1, dz], "base:stone");
            }
        }
        side.frames(40);
        side
    }

    fn at(&self, dx: i32, dy: i32, dz: i32) -> BlockPos {
        let [x, y, z] = self.origin;
        BlockPos::new(x + dx, y + dy, z + dz)
    }

    fn until(&mut self, what: &str, mut done: impl FnMut(&mut Self) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(60);
        while !done(self) {
            assert!(Instant::now() < deadline, "等待超时：{what}");
            self.frame(FrameInput::default());
        }
    }

    pub fn frame(&mut self, input: FrameInput) {
        if let Some(net) = &mut self.net {
            net.receive(&mut self.game, &self.items, &mut self.inv);
        }
        let mut survival = Survival {
            inv: &mut self.inv,
            items: &self.items,
            mode: Mode::Survival,
        };
        let out = self.game.frame_with(&input, DT, &mut survival);
        self.eye = out.camera.eye.as_vec3();
        if let Some(net) = &mut self.net {
            net.send(&mut self.game, DT);
        }
        std::thread::sleep(Duration::from_millis(2));
    }

    pub fn frames(&mut self, n: usize) {
        for _ in 0..n {
            self.frame(FrameInput::default());
        }
    }

    /// 等在途操作有回执，再走一秒半游戏时间。
    pub fn settle(&mut self) {
        self.until("命令回执", |s| {
            s.net.as_ref().is_none_or(|n| n.pending.is_empty())
        });
        self.frames(30);
        // 区块更新走会话线程，按墙钟再等一会儿；单机没有这一段。
        let deadline = Instant::now() + Duration::from_millis(700);
        while self.net.is_some() && Instant::now() < deadline {
            self.frame(FrameInput::default());
        }
    }

    /// 把场地里相对原点的一格改成 `block`。
    pub fn set(&mut self, rel: [i32; 3], block: &str) {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let id = self.game.registry().lookup(block).expect(block);
        if self.game.block(pos) == Some(id) {
            return;
        }
        match &self.net {
            Some(net) => {
                net.command(format!("/setblock {} {} {} {block}", pos.x, pos.y, pos.z));
                self.until(block, |s| s.game.block(pos) == Some(id));
            }
            None => assert!(self.game.set_block(pos, id).is_some(), "放不下 {block}"),
        }
    }

    /// 往背包里放 `count` 个 `key`，并拿在手上。
    pub fn hold(&mut self, key: &str, count: u32) {
        let item = self.items.id(key).expect(key);
        match &self.net {
            Some(net) => {
                net.command(format!("/give {key} {count}"));
                self.until(key, |s| s.count(key) >= count);
            }
            None => {
                let free = (0..9).find(|&i| self.inv.inv.get(i).is_none()).unwrap();
                self.inv.inv.set(free, Some(ItemStack::new(item, count)));
            }
        }
        let slot = (0..9)
            .find(|&i| self.inv.inv.get(i).is_some_and(|s| s.item == item))
            .expect("快捷栏里有这件物品");
        self.frame(FrameInput {
            slot_key: Some(slot),
            ..Default::default()
        });
        self.settle();
    }

    /// 准星移到相对原点的一点上。
    pub fn aim(&mut self, rel: [f32; 3]) {
        let [x, y, z] = self.origin;
        let point = Vec3::new(x as f32, y as f32, z as f32) + Vec3::from_array(rel);
        for _ in 0..4 {
            let player = self.game.player();
            let to = point - self.eye;
            let yaw = to.x.atan2(-to.z);
            let pitch = to.y.atan2(to.x.hypot(to.z));
            let turn = std::f32::consts::TAU;
            let dyaw = (yaw - player.look.yaw + turn / 2.).rem_euclid(turn) - turn / 2.;
            let delta = Vec2::new(dyaw, player.look.pitch - pitch) / player.cfg.sensitivity;
            self.frame(FrameInput {
                mouse_delta: delta,
                ..Default::default()
            });
        }
    }

    /// 朝视线方向走 `n` 帧，再停稳。
    pub fn walk(&mut self, n: usize) {
        for _ in 0..n {
            let movement = MoveInput {
                forward: 1.,
                ..Default::default()
            };
            self.frame(FrameInput {
                movement,
                ..Default::default()
            });
        }
        self.settle();
    }

    /// 右键点一下。
    pub fn click(&mut self) {
        self.frame(FrameInput {
            use_pressed: true,
            use_held: true,
            ..Default::default()
        });
        self.settle();
    }

    /// 按住左键直到相对原点的那一格空了。
    pub fn dig(&mut self, rel: [i32; 3]) {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let deadline = Instant::now() + Duration::from_secs(60);
        while self.game.block(pos) != Some(mw_world::AIR) {
            assert!(Instant::now() < deadline, "挖不掉");
            self.frame(FrameInput {
                attack_held: true,
                ..Default::default()
            });
        }
        self.settle();
    }

    pub fn count(&self, key: &str) -> u32 {
        let item = self.items.id(key).expect(key);
        let slots = self.inv.inv.slots().iter().chain(self.inv.pack.slots());
        let held = slots.flatten().filter(|s| s.item == item);
        held.map(|s| s.count).sum()
    }

    /// 记一格的方块名。
    pub fn see_block(&mut self, label: &str, rel: [i32; 3]) {
        let pos = self.at(rel[0], rel[1], rel[2]);
        let name = self
            .game
            .block(pos)
            .and_then(|id| self.game.registry().def(id))
            .map_or_else(String::new, |def| def.name.to_string());
        self.seen.push((label.into(), name));
    }

    /// 记整个背包里有什么。
    pub fn see_bag(&mut self) {
        let slots = self.inv.inv.slots().iter().chain(self.inv.pack.slots());
        let mut bag = std::collections::BTreeMap::new();
        for stack in slots.flatten() {
            *bag.entry(self.items.get(stack.item).key.clone())
                .or_insert(0) += stack.count;
        }
        self.seen.push(("整个背包".into(), format!("{bag:?}")));
    }

    /// 记背包里某样东西的件数。
    pub fn see_count(&mut self, key: &str) {
        let n = self.count(key).to_string();
        self.seen.push((format!("背包 {key}"), n));
    }
}

fn origin(dir: &std::path::Path) -> [i32; 3] {
    let floor = mw_save::read_world_meta(dir).unwrap().spawn.unwrap();
    floor.map(|v| v as i32)
}
