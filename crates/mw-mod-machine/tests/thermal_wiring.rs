//! With a furnace in place, thermal wiring must not discard the layout that
//! lets a single cable break or repair take the local path.

use mw_machine::{CableKind, Factory, Plant};
use mw_mod_machine::ThermalSite;
use mw_power::{FlowAllocator, Grid, GridSpec};
use mw_world::{
    coord, BlockDef, BlockId, BlockPos, BlockRegistry, Chunk, Face, Registry, World, AIR,
};

fn at(x: i32, z: i32) -> BlockPos {
    BlockPos::new(coord(x), 15, coord(z))
}

struct Site {
    world: World,
    factory: Factory,
    thermal: ThermalSite,
    ring: Vec<BlockPos>,
    wire: BlockId,
}

impl Site {
    fn new() -> Self {
        let mut reg = Registry::new();
        for (i, n) in ["wire", "smelting_furnace_t1"].iter().enumerate() {
            reg.register(BlockDef::solid(&format!("base:{n}"), i as u32 + 1))
                .unwrap();
        }
        let wire = reg.lookup("base:wire").unwrap();
        let furnace = reg.lookup("base:smelting_furnace_t1").unwrap();
        let mut factory = Factory::new(Plant::new(
            Grid::new(GridSpec::default()),
            Box::new(FlowAllocator),
        ));
        factory.cables.register(
            wire,
            CableKind {
                rated_tier: 3,
                capacity: 900,
            },
        );
        let thermal = ThermalSite::install(&mut factory, &reg);
        let mut world = World::new();
        let mut ring = Vec::new();
        for x in -3i32..=3 {
            for z in -2i32..=2 {
                if x.abs() == 3 || z.abs() == 2 {
                    ring.push(at(x, z));
                }
                for p in [at(x, z), at(x, z).neighbor(Face::PosY)] {
                    if !world.is_loaded(p.chunk()) {
                        world.insert_chunk(p.chunk(), Chunk::default());
                    }
                }
            }
        }
        world.drain_events();
        for &p in &ring {
            world.set_block(p, wire);
        }
        // 熔炉贴在 (0,2) 这格电缆上方，它的端子就是自己的位置。
        world.set_block(at(0, 2).neighbor(Face::PosY), furnace);
        let mut site = Site {
            world,
            factory,
            thermal,
            ring,
            wire,
        };
        site.step();
        site
    }

    fn step(&mut self) {
        let events = self.world.drain_events();
        self.factory.on_events(&self.world, &events);
        self.thermal
            .apply(&mut self.factory, &self.world, &events, |_| false);
    }

    fn edit(&mut self, pos: BlockPos, block: BlockId) {
        self.world.set_block(pos, block);
        self.step();
    }

    fn assert_slots(&self, missing: Option<BlockPos>) {
        for (i, &q) in self.ring.iter().enumerate() {
            let present = Some(q) != missing;
            assert_eq!(self.factory.cable_node(q), present.then_some(i), "{q:?}");
        }
    }
}

#[test]
fn local_cable_edits_still_hit_with_a_furnace_in_place() {
    let mut site = Site::new();
    site.assert_slots(None);
    let nodes = site.factory.plant.grid().spec().nodes;
    let (a, b) = (at(-1, -2), at(1, -2));
    let wire = site.wire;
    // 不相干的方块变化不能打乱接线。
    site.edit(at(2, 0).neighbor(Face::PosY), AIR);
    site.assert_slots(None);
    // 断开、修复、再断开远离熔炉的电缆：每一步都走局部改线，其余槽位编号不变。
    site.edit(a, AIR);
    site.assert_slots(Some(a));
    site.edit(a, wire);
    site.assert_slots(None);
    site.edit(b, AIR);
    site.assert_slots(Some(b));
    assert_eq!(site.factory.plant.grid().spec().nodes, nodes);
}

fn kiln_rig() -> (
    Registry,
    World,
    Factory,
    ThermalSite,
    BlockId,
    BlockId,
    BlockId,
) {
    let mut reg = Registry::new();
    for (i, n) in ["wire", "smelting_furnace_t1", "cooling_rack"]
        .iter()
        .enumerate()
    {
        reg.register(BlockDef::solid(&format!("base:{n}"), i as u32 + 1))
            .unwrap();
    }
    let wire = reg.lookup("base:wire").unwrap();
    let furnace = reg.lookup("base:smelting_furnace_t1").unwrap();
    let rack = reg.lookup("base:cooling_rack").unwrap();
    let mut factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    factory.cables.register(
        wire,
        CableKind {
            rated_tier: 3,
            capacity: 900,
        },
    );
    let thermal = ThermalSite::install(&mut factory, &reg);
    let world = World::new();
    (reg, world, factory, thermal, wire, furnace, rack)
}

#[test]
fn dismantling_kiln_and_rack_discards_bricks_orders_and_rack_items() {
    let (_, mut world, mut factory, mut thermal, wire, furnace, rack) = kiln_rig();
    let f_pos = BlockPos::new(1, 2, 3);
    let r_pos = BlockPos::new(2, 2, 3);
    world.insert_chunk(f_pos.chunk(), Chunk::default());
    world.drain_events();
    world.set_block(f_pos.neighbor(Face::NegY), wire);
    world.set_block(f_pos, furnace);
    world.set_block(r_pos, rack);
    let ev = world.drain_events();
    factory.on_events(&world, &ev);
    thermal.apply(&mut factory, &world, &ev, |_| false);

    thermal
        .command(
            0,
            format!("furnace_bricks {} {} {} 5", f_pos.x, f_pos.y, f_pos.z).as_bytes(),
        )
        .unwrap();
    thermal
        .command(
            0,
            format!("furnace_order {} {} {} 2 500", f_pos.x, f_pos.y, f_pos.z).as_bytes(),
        )
        .unwrap();
    thermal
        .command(
            0,
            format!("rack_put {} {} {} 3", r_pos.x, r_pos.y, r_pos.z).as_bytes(),
        )
        .unwrap();
    let (fs, rs) = thermal.snapshot();
    assert_eq!(fs[0].bricks, 5);
    assert_eq!(rs[0].cooling, 3);

    // 拆除方块后，按文档约定：炉砖、非物料口批次与冷却架计数不退回。
    world.set_block(f_pos, AIR);
    world.set_block(r_pos, AIR);
    let ev = world.drain_events();
    factory.on_events(&world, &ev);
    thermal.apply(&mut factory, &world, &ev, |_| false);
    assert!(thermal.take_dropped().is_empty());
    let (fs, rs) = thermal.snapshot();
    assert!(fs.is_empty() && rs.is_empty());

    // 重新放置得到全新设备，不残留旧炉砖或旧架上物品。
    world.set_block(f_pos, furnace);
    world.set_block(r_pos, rack);
    let ev = world.drain_events();
    factory.on_events(&world, &ev);
    thermal.apply(&mut factory, &world, &ev, |_| false);
    let (fs, rs) = thermal.snapshot();
    assert_eq!(fs[0].bricks, 0);
    assert_eq!((rs[0].cooling, rs[0].cooled), (0, 0));
}

#[test]
fn reloading_validates_rows_against_loaded_and_late_chunks() {
    let (reg, mut world, mut factory, mut thermal, _, furnace, rack) = kiln_rig();
    let keep = BlockPos::new(0, 1, 0);
    let gone_f = BlockPos::new(1, 1, 0);
    let gone_r = BlockPos::new(2, 1, 0);
    let far = BlockPos::new(40, 1, 0);
    for p in [keep, far] {
        world.insert_chunk(p.chunk(), Chunk::default());
    }
    world.drain_events();
    for (p, b) in [
        (keep, furnace),
        (gone_f, furnace),
        (gone_r, rack),
        (far, furnace),
    ] {
        world.set_block(p, b);
    }
    let ev = world.drain_events();
    thermal.apply(&mut factory, &world, &ev, |_| false);
    thermal.command(0, b"furnace_bricks 0 1 0 4").unwrap();
    let saved = thermal.save(0);

    // 读档世界：keep 仍在；gone_f/gone_r 已变空气；far 区块尚未载入。
    let mut loaded_world = World::new();
    loaded_world.insert_chunk(keep.chunk(), Chunk::default());
    loaded_world.set_block(keep, furnace);
    loaded_world.drain_events();
    let mut loaded_factory = Factory::new(Plant::new(
        Grid::new(GridSpec::default()),
        Box::new(FlowAllocator),
    ));
    let mut loaded_thermal = ThermalSite::install(&mut loaded_factory, &reg);
    loaded_thermal.load(&saved, 0).unwrap();

    // 即使 events 为空，读档后的首次 apply 也必须立即清除已加载区块中的残留行。
    loaded_thermal.apply(&mut loaded_factory, &loaded_world, &[], |_| false);
    let (fs, rs) = loaded_thermal.snapshot();
    assert!(rs.is_empty());
    let positions: Vec<_> = fs.iter().map(|f| f.pos).collect();
    assert_eq!(positions, vec![keep, far]);
    assert_eq!(fs.iter().find(|f| f.pos == keep).unwrap().bricks, 4);

    // far 区块随后载入且方块已是空气，对应残留行在 ChunkLoaded 时清除。
    loaded_world.insert_chunk(far.chunk(), Chunk::default());
    let ev = loaded_world.drain_events();
    loaded_thermal.apply(&mut loaded_factory, &loaded_world, &ev, |_| false);
    let (fs, _) = loaded_thermal.snapshot();
    assert_eq!(fs.iter().map(|f| f.pos).collect::<Vec<_>>(), vec![keep]);
}
