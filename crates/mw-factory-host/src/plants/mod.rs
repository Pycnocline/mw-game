//! 各座工厂的对照表：每座工厂一个文件，只写数据；这里负责按名字装配。
//!
//! 加一座工厂：新建一个文件写出它的 [`Plant`]，再在 [`PLANTS`] 里加一行。
//! 外壳、门、过滤单元和出入口是所有工厂共用的，在 `shared`。
//! 方块表或物品表里没有的名字不会进对照表，所以可以先写工序、后补方块。

mod alum;
mod assembly;
mod battery;
mod car;
mod copper;
mod glass;
mod nuclear;
mod pack;
mod pcb;
mod refinery;
pub(crate) mod shared;
mod ship;
mod silicon;
mod steel;
#[cfg(test)]
mod survival_tests;
mod water;

use mw_machine::{FluidIo, Mode, Recipe};
use mw_mod_plant::{Catalog, DeviceSpec, Module, Part, Res, Span};
use mw_plant_hall::{HallType, Need};
use mw_world::{BlockId, BlockRegistry};

use crate::Industry;
use std::collections::BTreeSet;

pub(crate) use nuclear::REACTOR_HALL;
pub(crate) use shared::is_plain_shell;

/// 全部工厂。下标就是厂房类型编号。
const PLANTS: [&Plant; 13] = [
    &silicon::PLANT,
    &steel::PLANT,
    &nuclear::PLANT,
    &pack::PLANT,
    &refinery::PLANT,
    &battery::PLANT,
    &car::PLANT,
    &alum::PLANT,
    &glass::PLANT,
    &ship::PLANT,
    &copper::PLANT,
    &pcb::PLANT,
    &water::PLANT,
];

/// 没接出料口就直接排掉的流体。
const DRAINS: [&str; 1] = ["waste_water"];

/// 一座工厂。
struct Plant {
    /// 厂房类型名。
    name: &'static str,
    /// 终端方块。
    terminal: &'static str,
    /// 开工最低洁净度，0 表示不要求。
    clean: u8,
    /// 其他厂房条件。
    needs: &'static [Need],
    /// 工序。同一座工厂里前道的产物会自动留给后道。
    /// 留空表示厂房只给里面的大型设备提供条件，不碰任何出入口。
    steps: &'static [Step],
}

/// 料与数量。
type Goods = &'static [(&'static str, u32)];

/// 一道工序：一种设备方块做一种东西。
struct Step {
    /// 设备方块。
    block: &'static str,
    /// 配方编号，同一种方块内不重复即可。
    recipe: u32,
    /// 设备档位。
    tier: u8,
    /// 投料，按件。
    inputs: Goods,
    /// 总装哪种载具：图纸编号，以及这道工序用图纸上的哪些东西；编号空着就没有。
    vehicle: (&'static str, assembly::Uses),
    /// 投入的流体，按毫升。
    fluids_in: Goods,
    /// 产物，按件。
    outputs: Goods,
    /// 产出的流体，按毫升。
    fluids_out: Goods,
    /// 工时，毫秒。
    ms: u64,
    /// 每秒用电。
    power: u64,
    /// 首个产物的件数是否按洁净度定。
    graded: bool,
    /// 要挨着哪些配套组件才开工；空着表示这种方块就是整台。
    modules: &'static [Module],
}

/// 按名字查编号；有一个查不到就整行作废。
fn ids<K>(list: &[(&'static str, u32)], find: impl Fn(&str) -> Option<K>) -> Option<Vec<(K, u32)>> {
    list.iter().map(|&(key, n)| Some((find(key)?, n))).collect()
}

impl Step {
    /// 什么都没填的一行，各厂在它上面改。
    const EMPTY: Step = Step {
        block: "",
        recipe: 1,
        tier: 1,
        inputs: &[],
        vehicle: ("", assembly::Uses::Fittings),
        fluids_in: &[],
        outputs: &[],
        fluids_out: &[],
        ms: 0,
        power: 0,
        graded: false,
        modules: &[],
    };

    fn recipe(&self, industry: &Industry) -> Option<Recipe> {
        let item = |key: &str| industry.items().id(key).map(|i| i.0);
        let fluid = |key: &str| industry.shop.fluid_id(key);
        let mut inputs = self.inputs.to_vec();
        let (plan, uses) = self.vehicle;
        if !plan.is_empty() {
            inputs.extend(uses.goods(plan)?);
        }
        Some(Recipe {
            id: self.recipe,
            min_tier: self.tier,
            inputs: ids(&inputs, item)?,
            outputs: ids(self.outputs, item)?,
            fluids: FluidIo {
                inputs: ids(self.fluids_in, fluid)?,
                outputs: ids(self.fluids_out, fluid)?,
                ..FluidIo::default()
            },
            modes: vec![Mode {
                duration_ms: self.ms,
                power: self.power,
            }],
        })
    }
}

/// 这种方块是不是厂房里的设备、配套组件、大机器的工序段或要配套的变压器，也就是右键有没有自己的页面。`block` 带 `base:`，朝向后缀可有可无。
pub fn is_plant_piece(block: &str) -> bool {
    let name = block.strip_prefix("base:").unwrap_or(block);
    let name = name.split(':').next().unwrap_or(name);
    let device = |p: &&Plant| p.steps.iter().any(|s| s.block == name);
    PLANTS.iter().any(device)
        || shared::MODULES.iter().any(|(m, _)| *m == name)
        || crate::rigs::has_page(name)
}

/// 厂房类型编号对应的终端方块，不带 `base:`。
pub(crate) fn terminal_block(hall: usize) -> Option<&'static str> {
    PLANTS.get(hall).map(|p| p.terminal)
}

/// 方块表里能当厂房外壳的全部方块：墙、门、过滤单元和出入口。
pub(crate) fn sealing_blocks(blocks: &dyn BlockRegistry) -> BTreeSet<BlockId> {
    let mut out = BTreeSet::new();
    shared::parts(|name, _| out.extend(blocks.lookup(&format!("base:{name}"))));
    out
}

/// 按方块名与当前物品表装配对照表。
pub(crate) fn catalog(blocks: &dyn BlockRegistry, industry: &Industry) -> Catalog {
    let mut out = Catalog::default();
    let drains = DRAINS.iter().filter_map(|key| industry.shop.fluid_id(key));
    out.drains = drains.map(Res::Fluid).collect();
    let block = |name: &str| blocks.lookup(&format!("base:{name}"));
    let mut put = |name: &str, part| {
        let Some(id) = block(name) else {
            return;
        };
        // 占多格的组件四个朝向各有编号。
        let turns = blocks.state(id).map_or(1, |s| s.kind.variants());
        let many = matches!(part, Part::Module(_));
        for id in (id.0..)
            .take(if many { turns.into() } else { 1 })
            .map(BlockId)
        {
            out.parts.insert(id, part);
            out.spans.insert(id, Span::of(blocks, id));
        }
    };
    shared::parts(&mut put);
    // 工序段只给一种设备用，也是配套。
    let modules = PLANTS.iter().flat_map(|p| p.steps).flat_map(|s| s.modules);
    let stages = modules.filter_map(|m| match m {
        Module::Stage(name) => Some(*name),
        _ => None,
    });
    for name in stages.chain(crate::rigs::EXTRAS) {
        put(name, Part::Module(Module::Stage(name)));
    }
    for (hall, plant) in PLANTS.into_iter().enumerate() {
        out.halls.push(HallType {
            name: plant.name.into(),
            min_cleanliness: plant.clean,
            needs: plant.needs.to_vec(),
            produces: !plant.steps.is_empty(),
        });
        if let Some(id) = block(plant.terminal) {
            out.parts.insert(id, Part::Terminal(hall));
        }
        for step in plant.steps {
            let (Some(id), Some(recipe)) = (block(step.block), step.recipe(industry)) else {
                continue;
            };
            // 占多格的整机四个朝向各有编号，都算同一种设备。
            let turns = blocks.state(id).map_or(1, |s| s.kind.variants());
            for turn in 0..u32::from(turns) {
                let part = Part::Device(out.devices.len());
                let id = BlockId(id.0 + turn);
                out.parts.insert(id, part);
                out.spans.insert(id, Span::of(blocks, id));
            }
            out.devices.push(DeviceSpec {
                hall,
                model: step.block.into(),
                recipe,
                graded: step.graded,
                modules: step.modules.to_vec(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::{catalog, PLANTS};

    /// 各厂做出来、由玩法包声明的载具物品。
    pub(super) fn vehicle_items() -> String {
        let steps = PLANTS.iter().flat_map(|p| p.steps);
        let made = steps.flat_map(|s| s.outputs).map(|o| o.0);
        let keys: BTreeSet<_> = made.filter(|k| k.starts_with("vehicle_")).collect();
        let one = |k| format!(r#"{{"key": "{k}", "name": "{k}", "category": "device"}}"#);
        let items: Vec<_> = keys.into_iter().map(one).collect();
        format!(r#"{{"items": [{}]}}"#, items.join(","))
    }

    /// 一个方块只能是一座工厂里的一道工序，否则后写的会悄悄盖掉先写的。
    #[test]
    fn every_block_has_one_role() {
        let mut seen = BTreeSet::new();
        for plant in PLANTS {
            assert!(seen.insert(plant.terminal), "{}", plant.terminal);
            for step in plant.steps {
                assert!(seen.insert(step.block), "{}", step.block);
                assert!(step.ms > 0, "{}", step.block);
                let made = step.outputs.len() + step.fluids_out.len();
                // 只有火炬一类的设备可以只吃不产。
                let burns = step.block.contains("flare") && !step.fluids_in.is_empty();
                assert!(made > 0 || burns, "{}", step.block);
                assert!(!step.graded || !step.outputs.is_empty(), "{}", step.block);
            }
        }
    }

    /// 名字写错的工序会被跳过；每一道都装上才说明方块、物品和流体名全对。
    #[test]
    fn every_step_resolves() {
        let mut reg = mw_world::Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
        mw_content::whole_machines::register_blocks(&mut reg).unwrap();
        for name in mw_mod_structure::KILN_BLOCKS {
            reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
        }
        let (items, recipes) = mw_content::default_items_with(&vehicle_items()).unwrap();
        let (state, _) = crate::FactoryState::open(&reg, items, &recipes, 1, None).unwrap();
        let ready = catalog(&reg, &state.industry).devices;
        let ready: BTreeSet<_> = ready.iter().map(|d| d.model.to_string()).collect();
        let steps = PLANTS.iter().flat_map(|p| p.steps);
        let lost: Vec<_> = steps
            .map(|s| s.block)
            .filter(|b| !ready.contains(*b))
            .collect();
        assert!(lost.is_empty(), "{lost:?}");
    }
}
