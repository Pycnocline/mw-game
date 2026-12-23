//! 1 亿档整条链里的搬运：库网经导出口给致密压缩机整批喂料，导入口整批收走致密核和钻机的矿。
//!
//! 期望值手算：储能塔核心要 5 种金属各 2304 颗致密核。压缩机 100 秒一批、一批并 64 份、
//! 每份 10000 锭，所以一种金属 36 批共 3600 秒，吃掉 2304 万锭。五种一台约 5 小时。

use mw_factory_host::FactoryState;
use mw_machine::{SiteKind, SiteSpec};
use mw_mod_vault::disk_for;
use mw_power::SourceKind;
use mw_vault::media::Medium;
use mw_vault::vault::Stock;
use mw_vault_host::VaultNet;
use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

const EXPORT: BlockPos = BlockPos::new(7, 4, 8);
const PRESS: BlockPos = BlockPos::new(8, 4, 8);
/// 压机的配套：液压站和装料段往西排，柜子贴在背面。
const PRESS_PARTS: [(&str, BlockPos); 4] = [
    ("press_pump", BlockPos::new(0, 4, 8)),
    ("seed_loader", BlockPos::new(-7, 4, 8)),
    ("plant_control:south", BlockPos::new(6, 4, 19)),
    ("plant_power:south", BlockPos::new(9, 4, 19)),
];
const IMPORT: BlockPos = BlockPos::new(9, 4, 8);
const DRILL: BlockPos = BlockPos::new(10, 4, 8);
const RACK: BlockPos = BlockPos::new(7, 6, 8);
const SOURCE: BlockPos = BlockPos::new(8, 2, 8);

#[test]
fn a_compressor_is_fed_and_emptied_through_the_vault_in_whole_batches() {
    let mut reg = Registry::new();
    mw_worldgen::palette::Palette::register(&mut reg).unwrap();
    mw_machine::register_machine_blocks(&mut reg).unwrap();
    mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    for name in mw_mod_structure::KILN_BLOCKS {
        reg.register(mw_world::BlockDef::solid(name, 0)).unwrap();
    }
    mw_vault::register_vault_blocks(&mut reg).unwrap();
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    let (items, mut recipes) = mw_content::default_items().unwrap();
    // 游戏里终局配方由玩法包追加；这里只取用到的铁核一条。
    let mut rows = mw_content::endgame_recipes::endgame_recipes().unwrap();
    rows.retain(|r| r["id"] == "shardm_endgame_dense_dense_core_iron");
    let text = serde_json::json!({ "recipes": rows }).to_string();
    let extra = mw_items::RecipeRegistry::from_json(&items, &text).unwrap();
    for recipe in extra.all() {
        recipes.add(recipe.clone()).unwrap();
    }
    let catalog = mw_content::default_items().unwrap().0;
    let (mut state, _) = FactoryState::open(&reg, items, &recipes, 1, None).unwrap();

    let mut world = World::new();
    for x in -2..2 {
        for z in 0..2 {
            world.insert_chunk(ChunkPos::new(x, 0, z), Chunk::filled(AIR));
        }
    }
    world.drain_events();
    let factory = &mut state.industry.shop.factory;
    let spec = SiteSpec {
        tier: 5,
        width: 1,
        priority: 0,
        kind: SiteKind::Source {
            kind: SourceKind::Free,
            max_output: 1000,
        },
    };
    factory.set_site_terminals_for("test", &[(SOURCE, spec)]);
    let mut put = |pos: BlockPos, name: &str| {
        let id = reg.lookup(&format!("base:{name}")).unwrap();
        world.set_block(pos, id);
    };
    put(BlockPos::new(8, 3, 8), "cable_t5");
    put(PRESS, "dense_compressor");
    for (name, at) in PRESS_PARTS {
        put(at, name);
    }
    put(EXPORT, "vault_port_out");
    put(IMPORT, "vault_port_in");
    put(DRILL, "bulk_drill_t1");
    for x in 7..=9 {
        put(BlockPos::new(x, 5, 8), "vault_line_light");
    }
    put(RACK, "vault_rack");
    let events = world.drain_events();
    let mut chests = mw_mod_logistics::site::Containers::new(&reg, 64);
    state.on_events(&world, &events, &mut chests);
    let factory = &mut state.industry.shop.factory;
    let i = factory.power.site_source(SOURCE).unwrap();
    factory.plant.grid_mut().set_free_output(i, 1000);

    let mut net = VaultNet::new(&reg);
    net.apply(&world, &events, &events);
    for slot in 0..2 {
        net.racks()
            .insert(RACK, slot, disk_for("vault_disk_7").unwrap())
            .unwrap();
    }
    let ingot = state.industry.items().id("iron_ingot").unwrap();
    let core = state.industry.items().id("dense_core_iron").unwrap();
    let loaded = net
        .stock(IMPORT)
        .unwrap()
        .insert(Medium::Item, ingot.0, 23_040_000);
    assert_eq!(loaded.rest, 0);
    // 钻机出料里先放一批矿，导入口应当整批收走。
    let ore = state.industry.items().id("iron_ore").unwrap();
    let f = &mut state.industry.shop.factory;
    let drill = f.machines.machine_at(DRILL).unwrap();
    f.plant.machine_mut(drill).output.insert(ore.0, 500_000);
    net.use_port(EXPORT, "base:vault_port_out", Some(ingot));

    for _ in 0..3602 {
        net.tick_orders(Some(&mut state), &world, &catalog, 1000);
        state.advance(1000).unwrap();
    }
    let stock = net.stock(IMPORT).unwrap();
    assert_eq!(stock.total(Medium::Item, ore.0), 500_000);
    assert_eq!(stock.total(Medium::Item, core.0), 2304);
    assert_eq!(stock.total(Medium::Item, ingot.0), 0);
}
