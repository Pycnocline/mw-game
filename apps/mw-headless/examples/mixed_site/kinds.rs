//! 场景用的方块表，以及从配方表取出的机器种类。不写死设备名，新机器进表就自动进场景。
use mw_factory_host::FactoryState;
use mw_mod_logistics::site::Containers;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};
use std::collections::BTreeMap;

/// 场景所在高度。
pub const Y: i32 = 1;

/// 一种机器和它的配方（每条配方的原料键与数量）。
pub struct Kind {
    pub station: String,
    pub recipes: Vec<Vec<(String, u32)>>,
}

pub fn registry() -> Result<Registry, String> {
    let mut reg = Registry::new();
    mw_machine::register_machine_blocks(&mut reg)?;
    mw_content::shard_blocks::register_shell_blocks(&mut reg)?;
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg)?;
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0))?;
    }
    Ok(reg)
}

/// 一档电源带得动的机器：名字里没有二档以上的档位后缀。
fn low_tier(station: &str) -> bool {
    station
        .split('_')
        .find_map(|p| p.strip_prefix('t').and_then(|n| n.parse::<u8>().ok()))
        .is_none_or(|tier| tier <= 1)
}

/// 按配方表列出一档电源带得动、放下后确实是机器的种类。
pub fn kinds(reg: &Registry) -> Result<Vec<Kind>, String> {
    let (items, book) = mw_content::default_items().map_err(|e| format!("{e:?}"))?;
    let mut by: BTreeMap<String, Vec<Vec<(String, u32)>>> = BTreeMap::new();
    for r in book.all().iter().filter(|r| !r.is_grid()) {
        let inputs = r
            .ingredients()
            .iter()
            .map(|s| (items.get(s.item).key.clone(), s.count))
            .collect();
        by.entry(r.station.clone()).or_default().push(inputs);
    }
    let all = by
        .into_iter()
        .filter(|(s, _)| low_tier(s) && reg.lookup(&format!("base:{s}")).is_some())
        .map(|(station, recipes)| Kind { station, recipes })
        .collect();
    usable(reg, all)
}

/// 只留放下后确实成为机器的方块。
fn usable(reg: &Registry, kinds: Vec<Kind>) -> Result<Vec<Kind>, String> {
    let (items, book) = mw_content::default_items().map_err(|e| format!("{e:?}"))?;
    let (mut state, _) = FactoryState::open(reg, items, &book, 1, None)?;
    let mut world = World::new();
    for cx in 0..=(kinds.len() as i32 * 2 / 16) {
        world.insert_chunk(ChunkPos::new(cx, 0, 0), Chunk::filled(AIR));
    }
    world.drain_events();
    for (i, k) in kinds.iter().enumerate() {
        let id = reg
            .lookup(&format!("base:{}", k.station))
            .ok_or("缺少方块")?;
        world.set_block(BlockPos::new(i as i32 * 2, Y, 1), id);
    }
    let events = world.drain_events();
    state.on_events(&world, &events, &mut Containers::new(reg, 64));
    Ok(kinds
        .into_iter()
        .enumerate()
        .filter(|(i, _)| {
            state
                .industry
                .is_machine(BlockPos::new(*i as i32 * 2, Y, 1))
        })
        .map(|(_, k)| k)
        .collect())
}
