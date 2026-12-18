//! 世界里掉在地上的物品：把 `mw-drops` 接到方块、机器、玩家和存档上。
//!
//! 生存里挖方块、拆机器都不再直接进背包，而是落成掉落物，玩家走近自动捡起；
//! 背包放不下的留在地上。创造里拆方块没有掉落。

use crate::saving::Saving;
use crate::survival::{Bindings, Mode, Survival};
use glam::Vec3;
use mw_drops::{Drops, Field};
use mw_items::{ItemId, ItemRegistry, ItemStack};
use mw_machine::Dropped;
use mw_save::{load_all, save_all, Persist, StateStore};
use mw_world::fluid::flow_vector;
use mw_world::{BlockAccess, BlockPos, BlockRegistry, World};

/// 刚落下的物品多久后才能被捡起（秒），避免挖开方块的瞬间就吸进背包。
const FRESH_DELAY: f32 = 0.4;
/// 玩家丢出的物品的冷却，丢出去不会立刻又被吸回来。
const THROWN_DELAY: f32 = 1.6;

/// 脚下的世界：没加载的区块当作实心，物品不会掉进虚空。
struct Ground<'a> {
    world: &'a World,
    reg: &'a dyn BlockRegistry,
}

impl Ground<'_> {
    fn block(&self, c: [i32; 3]) -> Option<mw_world::BlockId> {
        self.world.block(BlockPos::new(c[0], c[1], c[2]))
    }
}

impl Field for Ground<'_> {
    fn solid(&self, c: [i32; 3]) -> bool {
        self.block(c)
            .is_none_or(|b| self.reg.is_solid(b) && !self.reg.is_liquid(b))
    }

    fn wet(&self, c: [i32; 3]) -> bool {
        self.block(c).is_some_and(|b| self.reg.is_liquid(b))
    }

    fn flow(&self, c: [i32; 3]) -> [f32; 2] {
        let f = flow_vector(self.world, self.reg, BlockPos::new(c[0], c[1], c[2]));
        let len = (f[0] * f[0] + f[1] * f[1]).sqrt();
        if len < 1e-3 {
            return [0.0; 2];
        }
        let speed = (len * 0.4).min(1.6);
        [f[0] / len * speed, f[1] / len * speed]
    }
}

/// 世界里全部的掉落物，及其存档。
pub(crate) struct Loose {
    drops: Drops,
}

impl Loose {
    /// 新建并读档。
    pub(crate) fn open(saving: Option<&Saving>) -> Self {
        let mut me = Self {
            drops: Drops::new(),
        };
        if let Some(s) = saving {
            for problem in s.with_store(|store| me.load_state(store)) {
                eprintln!("存档里的掉落物读不出：{problem}");
            }
        }
        me
    }

    /// 给渲染和测试看的全部掉落物。
    pub(crate) fn all(&self) -> &Drops {
        &self.drops
    }

    pub(crate) fn drops_mut(&mut self) -> &mut Drops {
        &mut self.drops
    }

    /// 生存里拆掉一格方块：掉出对应的物品。创造里没有掉落。
    pub(crate) fn drop_broken(
        &mut self,
        items: &ItemRegistry,
        mode: Mode,
        bindings: &Bindings,
        block: mw_world::BlockId,
        at: BlockPos,
    ) {
        if mode != Mode::Survival {
            return;
        }
        if let Some(item) = bindings.item_of(block) {
            let c = center(at);
            self.drops
                .scatter(c, item.0, 1, items.max_stack(item), FRESH_DELAY);
        }
    }

    /// 机器还出的物品落在机器原来的位置；流体洒在地上不进背包，原样带回。
    pub(crate) fn drop_from_machines(
        &mut self,
        items: &ItemRegistry,
        dropped: Vec<Dropped>,
    ) -> Vec<Dropped> {
        let mut spilled = Vec::new();
        for d in dropped {
            let c = center(d.pos);
            for &(item, n) in &d.items {
                self.drops
                    .scatter(c, item, n, items.max_stack(ItemId(item)), FRESH_DELAY);
            }
            if !d.fluids.is_empty() {
                spilled.push(Dropped {
                    pos: d.pos,
                    items: Vec::new(),
                    fluids: d.fluids,
                });
            }
        }
        spilled
    }

    /// 玩家从眼睛位置朝视线方向丢出一堆物品。
    pub(crate) fn throw(&mut self, eye: Vec3, forward: Vec3, stack: ItemStack) {
        let start = eye + forward * 0.4 - Vec3::Y * 0.2;
        let v = forward * 5.0 + Vec3::Y * 1.5;
        self.drops.spawn(
            start.to_array(),
            v.to_array(),
            stack.item.0,
            stack.count,
            THROWN_DELAY,
        );
    }

    /// 每帧：推进物理，近处的被捡进背包。`eye` 是玩家眼睛位置，身体中心在它下面一点。
    pub(crate) fn step(
        &mut self,
        world: &World,
        reg: &dyn BlockRegistry,
        dt: f32,
        eye: Vec3,
        survival: Option<&mut Survival<'_>>,
    ) -> Vec<String> {
        let ground = Ground { world, reg };
        let items = survival.as_deref().map(|s| s.items);
        let limit = |item: u32| items.map_or(64, |r| r.max_stack(ItemId(item)));
        self.drops.tick(dt, &ground, &limit);
        let Some(s) = survival else {
            return Vec::new();
        };
        let mut accept = |item: u32, n: u32| {
            let left = s.give_all([ItemStack::new(ItemId(item), n)]);
            left.iter().map(|x| x.count).sum()
        };
        let body = eye - Vec3::Y * 0.7;
        self.drops.collect(body.to_array(), dt, &mut accept);
        Vec::new()
    }
}

fn center(p: BlockPos) -> [f32; 3] {
    [p.x as f32 + 0.5, p.y as f32 + 0.5, p.z as f32 + 0.5]
}

struct Domain<'a>(&'a mut Drops);

impl Persist for Domain<'_> {
    fn domain(&self) -> &'static str {
        "drops"
    }

    fn save_state(&self) -> Vec<u8> {
        self.0.to_bytes()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0.restore(bytes).map_err(|e| e.to_string())
    }
}

impl Loose {
    /// 写进存储，返回没写成的域和原因。
    pub(crate) fn save_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let d = Domain(&mut self.drops);
        save_all(store, &[&d])
            .into_iter()
            .map(|(d, e)| format!("{d}：{e}"))
            .collect()
    }

    fn load_state(&mut self, store: &mut dyn StateStore) -> Vec<String> {
        let mut d = Domain(&mut self.drops);
        load_all(store, &mut [&mut d])
    }
}
