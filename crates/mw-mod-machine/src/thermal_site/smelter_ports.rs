//! 冶炼炉的口：物料入口、出料口、流体入口、耗材口与排放口（均暂定，待设计），以及炉子认识的物品与流体编号。
//!
//! 口是普通工场机器，炉子只持弱句柄。入口口的库存对每种物品默认容量 0，只给映射矿种开容量，
//! 所以物品管送来别的物品时被口拒收（留在管里或箱里），不会塞满入口口。
use super::smelter_io::Ore;
use mw_content::shard_items::smelter_balance as bal;
use mw_machine::{Factory, Machine};
use mw_structure::industry_structures_2::liner_max_mdeg;
use mw_structure::{Formed, PortKind};
use mw_world::{BlockAccess, BlockId, BlockPos, BlockRegistry};
use std::sync::{Arc, RwLock, Weak};

type Handle = Option<Weak<RwLock<Machine>>>;

/// 炉子认识的物品与流体：可入炉的矿、炉渣、烟尘、耐火砖、炉衬物品（连档位）与冷却液。绑定物品表后才有。
#[derive(Clone, Default)]
pub(super) struct Kinds {
    pub ores: Arc<[Ore]>,
    pub slag: Option<u32>,
    pub soot: Option<u32>,
    pub brick: Option<u32>,
    pub liners: Arc<[(u32, u8)]>,
    pub coolant: Option<u32>,
}

/// 口方块的登记编号：物料入口、出料口、流体入口、耗材口、排放口。方块表里没有的当作没有。
#[derive(Clone)]
pub(super) struct PortBlocks {
    item_in: Option<BlockId>,
    item_out: Option<BlockId>,
    fluid_in: Vec<BlockId>,
    supply: Option<BlockId>,
    exhaust: Option<BlockId>,
}

impl PortBlocks {
    pub(super) fn new(blocks: &dyn BlockRegistry) -> Self {
        use mw_structure::smelter_blueprint::*;
        Self {
            item_in: blocks.lookup(ITEM_IN_BLOCK),
            item_out: blocks.lookup(ITEM_OUT_BLOCK),
            fluid_in: fluid_in_blocks()
                .iter()
                .filter_map(|n| blocks.lookup(n))
                .collect(),
            supply: blocks.lookup(SUPPLY_BLOCK),
            exhaust: blocks.lookup(EXHAUST_BLOCK),
        }
    }

    /// 成形结构里真正放了口方块的格（壳格兼作口位），按方块名区分。有物料口才算物料模式；
    /// 流体入口、耗材口、排放口只在物料模式里生效，单独一个这样的口不改变旧行为。
    pub(super) fn ports_of(
        &self,
        f: &Formed,
        world: &dyn BlockAccess,
        factory: &Factory,
        kinds: &Kinds,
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
                fluid_at: f
                    .ports
                    .iter()
                    .find(|(p, k)| {
                        *k == PortKind::FluidIn
                            && world.block(*p).is_some_and(|b| self.fluid_in.contains(&b))
                    })
                    .map(|(p, _)| *p),
                supply_at: find(PortKind::Supply, self.supply),
                exhaust_at: find(PortKind::Exhaust, self.exhaust),
                ..Ports::default()
            };
            ports.relink(factory, kinds);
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
    pub supply_at: Option<BlockPos>,
    pub exhaust_at: Option<BlockPos>,
    pub input: Handle,
    pub output: Handle,
    pub fluid: Handle,
    pub supply: Handle,
    pub exhaust: Handle,
}

impl Ports {
    /// 句柄没接上或机器已被换掉的，按位置重新接；新接上的入口口给映射矿开容量，
    /// 新接上的耗材口给耐火砖与每种炉衬开容量。
    pub(super) fn relink(&mut self, factory: &Factory, kinds: &Kinds) {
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
                kinds
                    .ores
                    .iter()
                    .for_each(|o| m.input.set_capacity(o.ore, bal::PORT_CAP));
            }
        }
        if fix(self.supply_at, &mut self.supply) {
            if let Some(m) = self.supply.as_ref().and_then(Weak::upgrade) {
                let mut m = m.write().unwrap_or_else(|e| e.into_inner());
                if let Some(b) = kinds.brick {
                    m.input.set_capacity(b, bal::SUPPLY_CAP);
                }
                kinds
                    .liners
                    .iter()
                    .for_each(|&(l, _)| m.input.set_capacity(l, bal::LINER_SLOT_CAP));
            }
        }
        fix(self.output_at, &mut self.output);
        fix(self.fluid_at, &mut self.fluid);
        fix(self.exhaust_at, &mut self.exhaust);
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

impl Ports {
    /// 耗材口里的耐火砖补进炉：炉里不足 [`bal::BRICK_BUFFER`] 块时取到够，返回补进的块数。
    /// 没有耗材口、口机器没接上或没有砖都返回 0。
    pub(super) fn feed_bricks(&self, kinds: &Kinds, in_furnace: u32) -> u32 {
        let (Some(brick), Some(m)) = (kinds.brick, self.supply.as_ref().and_then(Weak::upgrade))
        else {
            return 0;
        };
        let need = bal::BRICK_BUFFER.saturating_sub(in_furnace);
        let mut m = m.write().unwrap_or_else(|e| e.into_inner());
        m.input.extract(brick, need)
    }

    /// 炉衬格里最高一档炉衬允许的目标炉温（度）；没有耗材口或没装炉衬返回 `None`，不设上限。
    pub(super) fn liner_cap_deg(&self, kinds: &Kinds) -> Option<u32> {
        let m = self.supply.as_ref().and_then(Weak::upgrade)?;
        let m = m.read().unwrap_or_else(|e| e.into_inner());
        let tier = kinds
            .liners
            .iter()
            .filter(|&&(l, _)| m.input.count(l) > 0)
            .map(|&(_, t)| t)
            .max()?;
        liner_max_mdeg(tier).map(|md| md / 1000)
    }

    /// 排放口里还放得下几件烟尘；没有排放口（或炉子不认识烟尘）返回 `None`，不产烟尘。
    /// 口在位置上但机器没接上按 0 计，所以口被换掉时炉子不放行新批。
    pub(super) fn soot_space(&self, kinds: &Kinds) -> Option<u32> {
        self.exhaust_at?;
        let soot = kinds.soot?;
        Some(
            self.exhaust
                .as_ref()
                .and_then(Weak::upgrade)
                .map_or(0, |m| {
                    m.read()
                        .unwrap_or_else(|e| e.into_inner())
                        .output
                        .space(soot)
                }),
        )
    }
}
