//! 冶炼炉的口：物料入口、出料口与流体入口（均暂定，待设计），以及炉子认识的物品与流体编号。
//!
//! 口是普通工场机器，炉子只持弱句柄。入口口的库存对每种物品默认容量 0，只给映射矿种开容量，
//! 所以物品管送来别的物品时被口拒收（留在管里或箱里），不会塞满入口口。
use super::smelter_io::Ore;
use mw_content::shard_items::smelter_balance as bal;
use mw_machine::{Factory, Machine};
use mw_structure::{Formed, PortKind};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry, World};
use std::sync::{Arc, RwLock, Weak};

type Handle = Option<Weak<RwLock<Machine>>>;

/// 炉子认识的物品与流体：可入炉的矿、炉渣物品、冷却液。绑定物品表后才有。
#[derive(Clone, Default)]
pub(super) struct Kinds {
    pub ores: Arc<[Ore]>,
    pub slag: Option<u32>,
    pub coolant: Option<u32>,
}

/// 口方块的登记编号：物料入口、出料口、流体入口。方块表里没有的当作没有。
#[derive(Clone, Copy)]
pub(super) struct PortBlocks {
    item_in: Option<BlockId>,
    item_out: Option<BlockId>,
    fluid_in: Option<BlockId>,
}

impl PortBlocks {
    pub(super) fn new(blocks: &dyn BlockRegistry) -> Self {
        use mw_structure::smelter_blueprint::*;
        Self {
            item_in: blocks.lookup(ITEM_IN_BLOCK),
            item_out: blocks.lookup(ITEM_OUT_BLOCK),
            fluid_in: blocks.lookup(FLUID_IN_BLOCK),
        }
    }

    /// 成形结构里真正放了口方块的格（壳格兼作口位），按方块名区分。有物料口才算物料模式；
    /// 流体入口只在物料模式里生效，单独一个流体口不改变旧行为。
    pub(super) fn ports_of(
        &self,
        f: &Formed,
        world: &World,
        factory: &Factory,
        ores: &[Ore],
    ) -> Option<Ports> {
        let find = |kind: PortKind, block: Option<BlockId>| {
            f.ports
                .iter()
                .find(|(p, k)| *k == kind && block.is_some() && world.block(*p) == block)
                .map(|(p, _)| *p)
        };
        let input_at = find(PortKind::ItemIn, self.item_in);
        let output_at = find(PortKind::ItemOut, self.item_out);
        (input_at.is_some() || output_at.is_some()).then(|| {
            let mut ports = Ports {
                input_at,
                output_at,
                fluid_at: find(PortKind::FluidIn, self.fluid_in),
                ..Ports::default()
            };
            ports.relink(factory, ores);
            ports
        })
    }
}

/// 口机器的弱句柄；口被拆走后句柄失效，读写都当作没有。
#[derive(Clone, Default)]
pub(super) struct Ports {
    /// 口方块的位置；机器晚于结构出现（读档、区块加载）时据此补接句柄。
    pub input_at: Option<BlockPos>,
    pub output_at: Option<BlockPos>,
    pub fluid_at: Option<BlockPos>,
    pub input: Handle,
    pub output: Handle,
    pub fluid: Handle,
}

impl Ports {
    /// 句柄没接上或机器已被换掉的，按位置重新接；新接上的入口口给 `ores` 开容量。
    pub(super) fn relink(&mut self, factory: &Factory, ores: &[Ore]) {
        let fix = |at: Option<BlockPos>, h: &mut Handle| {
            if h.as_ref().is_some_and(|w| w.strong_count() > 0) {
                return false;
            }
            *h = at.and_then(|p| {
                let id = factory.machines.machine_at(p)?;
                factory.plant.machine_handle(id)
            });
            h.is_some()
        };
        if fix(self.input_at, &mut self.input) {
            if let Some(m) = self.input.as_ref().and_then(Weak::upgrade) {
                let mut m = m.write().unwrap_or_else(|e| e.into_inner());
                ores.iter()
                    .for_each(|o| m.input.set_capacity(o.ore, bal::PORT_CAP));
            }
        }
        fix(self.output_at, &mut self.output);
        fix(self.fluid_at, &mut self.fluid);
    }

    /// 流体入口口里的冷却液毫升数；没有该口的炉子不要求冷却液，返回 `None`。
    /// 口在位置上但机器没接上、罐里不是冷却液，都按 0 计。
    pub(super) fn coolant_ml(&self, coolant: Option<u32>) -> Option<u32> {
        self.fluid_at?;
        let tank = self.fluid.as_ref().and_then(Weak::upgrade).and_then(|m| {
            m.read()
                .unwrap_or_else(|e| e.into_inner())
                .tanks_in
                .first()
                .cloned()
        });
        let held = tank.and_then(|t| t.read().unwrap_or_else(|e| e.into_inner()).contents());
        Some(match (held, coolant) {
            (Some((f, ml)), Some(c)) if f == c => ml,
            _ => 0,
        })
    }

    /// 从流体入口口的罐里扣 `ml` 毫升冷却液；调用前已用 [`Self::coolant_ml`] 确认够。
    pub(super) fn drain_coolant(&self, ml: u32) {
        let tank = self.fluid.as_ref().and_then(Weak::upgrade).and_then(|m| {
            m.read()
                .unwrap_or_else(|e| e.into_inner())
                .tanks_in
                .first()
                .cloned()
        });
        if let Some(t) = tank {
            t.write().unwrap_or_else(|e| e.into_inner()).drain(ml);
        }
    }
}
