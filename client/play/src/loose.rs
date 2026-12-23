//! 世界里掉在地上的物品：把 `mw-drops` 接到方块、机器、玩家和存档上。
//!
//! 生存里挖方块、拆机器都不再直接进背包，而是落成掉落物，玩家走近自动捡起；
//! 背包放不下的留在地上（在附着空间内则留在原空间内）。创造里拆方块没有掉落。

use crate::dropped::{max_stack_or, Dropped};
use crate::saving::Saving;
use crate::survival::{Bindings, Mode, Survival};
use glam::Vec3;
use mw_items::{ItemRegistry, ItemStack};
use mw_mod_drops::{DropEnv, DropLocation, DropsSystem, Field, MaterialDef, MaterialId};
use mw_player::{PlayerConfig, Surface};
use mw_save::{load_all, save_all, Persist, StateStore};
use mw_world::fluid::drift;
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World};
use std::sync::Arc;

/// 将 `mw-player` 的标准表面类别映射为共享稳定材质标识。
pub(crate) fn surface_material_id(surface: Surface) -> MaterialId {
    let key = match surface {
        Surface::Plain => "base:plain",
        Surface::Ice => "base:ice",
        Surface::Sand => "base:sand",
        Surface::Mud => "base:mud",
        Surface::Snow => "base:snow",
    };
    MaterialId(key.to_owned())
}

/// 按方块名和已冻结物理注册表映射到共享表面材质定义。
pub(crate) fn block_material_in(
    reg: &dyn BlockRegistry,
    block: Option<BlockId>,
    physics: &mw_physics::PhysicsRegistry,
) -> (MaterialId, MaterialDef) {
    let name = block
        .and_then(|id| reg.def(id))
        .map_or("", |d| d.name.as_str());
    let id = if let Some(mat) = physics.block_material(name) {
        mat.clone()
    } else {
        let surface = match name.strip_prefix("base:").unwrap_or(name) {
            "ice" => Surface::Ice,
            "sand" | "red_sand" | "gravel" => Surface::Sand,
            "clay" | "silt" => Surface::Mud,
            "snow" => Surface::Snow,
            _ => Surface::Plain,
        };
        surface_material_id(surface)
    };
    let def = if id.as_str() == mw_physics::DEFAULT_MATERIAL_ID {
        PlayerConfig::default().surface_material(&id)
    } else {
        physics.material_or_default(&id)
    };
    (id, def)
}

/// 脚下的世界：没加载的区块当作实心，物品不会掉进虚空。
struct Ground<'a> {
    world: &'a World,
    reg: &'a dyn BlockRegistry,
    physics: &'a mw_physics::PhysicsRegistry,
}

impl Ground<'_> {
    fn block(&self, c: [i32; 3]) -> Option<BlockId> {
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
        drift(self.world, self.reg, BlockPos::new(c[0], c[1], c[2]))
    }

    fn material_id(&self, c: [i32; 3]) -> MaterialId {
        block_material_in(self.reg, self.block(c), self.physics).0
    }

    fn material(&self, c: [i32; 3]) -> MaterialDef {
        block_material_in(self.reg, self.block(c), self.physics).1
    }
}

/// 世界里全部的掉落物，及其存档。
pub(crate) struct Loose {
    drops: DropsSystem,
}

impl Loose {
    /// 新建并读档。
    pub(crate) fn open(saving: Option<&Saving>, items: Arc<ItemRegistry>) -> Self {
        // 接入物品表只为让域视图能给出稳定键；存档仍是 `drops` v1/v2/v3 字节。
        let mut me = Self {
            drops: DropsSystem::default().with_items(items),
        };
        if let Some(s) = saving {
            for problem in s.with_store(|store| me.load_state(store)) {
                eprintln!("存档里的掉落物读不出：{problem}");
            }
        }
        me
    }

    /// 给渲染和测试看的全部掉落物。
    pub(crate) fn all(&self) -> &DropsSystem {
        &self.drops
    }

    pub(crate) fn drops_mut(&mut self) -> &mut DropsSystem {
        &mut self.drops
    }

    /// 生存里拆掉一格方块：掉出对应的物品到普通世界。创造里没有掉落。
    pub(crate) fn drop_broken(
        &mut self,
        items: &ItemRegistry,
        mode: Mode,
        bindings: &Bindings,
        block: BlockId,
        at: BlockPos,
    ) {
        self.drop_broken_in(DropLocation::overworld(), items, mode, bindings, block, at);
    }

    /// 生存里在指定附着空间内拆掉一格方块：物品留在原空间局部坐标内，不退回主世界。
    pub(crate) fn drop_broken_in(
        &mut self,
        loc: DropLocation,
        items: &ItemRegistry,
        mode: Mode,
        bindings: &Bindings,
        block: BlockId,
        at: BlockPos,
    ) {
        if mode != Mode::Survival {
            return;
        }
        if let Some(item) = bindings.drop_of(block) {
            self.drops
                .broken_in(loc, [at.x, at.y, at.z], item.0, 1, items.max_stack(item));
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
            for &(item, n) in &d.items {
                self.drops.broken(
                    [d.pos.x, d.pos.y, d.pos.z],
                    item,
                    n,
                    max_stack_or(items, item),
                );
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

    /// 玩家从眼睛位置朝视线方向丢出一堆物品（普通世界）。
    pub(crate) fn throw(&mut self, eye: Vec3, forward: Vec3, stack: ItemStack) {
        self.drops.throw(
            eye.to_array(),
            forward.to_array(),
            stack.item.0,
            stack.count,
        );
    }

    /// 玩家在指定空间/参考系内从出手点以含相对速度的初速丢出一堆物品。
    pub(crate) fn throw_in_with_vel(
        &mut self,
        loc: DropLocation,
        start: [f32; 3],
        vel: [f32; 3],
        stack: ItemStack,
    ) {
        self.drops
            .spawn_in(loc, start, vel, stack.item.0, stack.count, 1.6);
    }

    /// 玩家在指定空间/参考系内从眼睛位置朝视线方向丢出一堆物品。
    pub(crate) fn throw_in(
        &mut self,
        loc: DropLocation,
        eye: Vec3,
        forward: Vec3,
        stack: ItemStack,
    ) {
        let mut start = (eye + forward * 0.4).to_array();
        start[1] -= 0.2;
        let mut vel = (forward * 5.0).to_array();
        vel[1] += 1.5;
        self.throw_in_with_vel(loc, start, vel, stack);
    }

    /// 每帧：推进普通世界掉落物理，近处的普通世界掉落被吸向玩家。
    ///
    /// 附着空间内的掉落物不会在此被普通世界地形或重力误推。
    /// 真正的拾取不在这里：够近的掉落由动作钩子按编号发 `Pickup` 请求，经 `mw-actions` 入包。
    pub(crate) fn step(
        &mut self,
        world: &World,
        reg: &dyn BlockRegistry,
        physics: &mw_physics::PhysicsRegistry,
        dt: f32,
        eye: Vec3,
        survival: Option<&mut Survival<'_>>,
    ) {
        let items = survival.as_deref().map(|s| s.items);
        let limit = |item: u32| items.map_or(64, |r| max_stack_or(r, item));
        let env = DropEnv::base_overworld();
        let overworld = DropLocation::overworld();
        self.drops.step_in(
            &overworld,
            dt,
            &env,
            &Ground {
                world,
                reg,
                physics,
            },
            &limit,
        );
        if survival.is_some() {
            let body = crate::actions::body(eye);
            self.drops
                .collect_in(&overworld, body.to_array(), dt, &mut |_, n| n);
        }
    }
}

struct Domain<'a>(&'a mut DropsSystem);

impl Persist for Domain<'_> {
    fn domain(&self) -> &'static str {
        "drops"
    }

    fn save_state(&self) -> Vec<u8> {
        self.0.legacy_bytes()
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), String> {
        self.0.load_legacy(bytes)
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
