//! 工业分片接入单机：机器壳方块排在旧方块之后，放置物品与机器配方可用。
//! 只在默认的工厂特性下编译。
#![cfg(feature = "factory")]

use mw_play::VoxelGame;
use mw_stream::StreamConfig;
use mw_world::BlockPos;
use mw_world::BlockRegistry;

fn game() -> VoxelGame {
    let cfg = StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    };
    VoxelGame::new(7, cfg).unwrap()
}

#[test]
fn shell_blocks_follow_every_old_block_and_have_items() {
    let g = game();
    let reg = g.registry();
    let id = |n: &str| reg.lookup(n).unwrap_or_else(|| panic!("缺少方块 {n}")).0;
    // 门、床、窑炉部件都是旧表里更靠后的方块，机器壳须在它们之后。
    let last_old = ["base:bed", "base:wooden_door_upper_open"]
        .iter()
        .map(|n| id(n))
        .max()
        .unwrap();
    for n in ["base:crusher_t2", "base:shell_t1", "base:battery_t2"] {
        assert!(id(n) > last_old, "{n} 应排在旧方块之后");
    }
    // 已有的机器保持原编号位置，不被重复登记。
    assert!(id("base:crusher") < last_old);
    let items = g.items();
    for key in ["crusher_t2", "shell_t1", "battery_t2"] {
        assert!(items.id(key).is_some(), "缺少放置物品 {key}");
    }
}

#[test]
fn provisional_machine_recipes_reach_the_crusher_station() {
    let g = game();
    let count = |recipes: &mw_items::RecipeRegistry| {
        let all = recipes.at_station("crusher");
        all.filter(|r| r.id.starts_with("shardm_")).count()
    };
    // 内容包里的压碎机配方一条不少；终局包还会另加。
    let (_, content) = mw_content::default_items().unwrap();
    assert!(count(&content) > 0);
    assert!(count(g.recipes()) >= count(&content));
}

mod shell_machine_line {
    //! 合成、放下、接电、灌料、推进游戏时间，二档压板机真的出板。
    use mw_items::{Grid, ItemStack, Kind};
    use mw_play::{default_items, Industry};
    use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

    fn registry() -> Registry {
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        reg
    }

    fn at(x: i32) -> BlockPos {
        BlockPos::new(x, 1, 1)
    }

    /// 返回 (成品数, 剩余原料数)。`wired` 为假时不放电缆。
    fn run(wired: bool) -> (u32, u32) {
        let (items, recipes) = default_items().unwrap();
        // 在工作台摆出配方的格子，做出二档压板机。
        let recipe = recipes.get("shardm_shell_press_t2").expect("升级配方");
        let Kind::Shaped { cells, .. } = &recipe.kind else {
            panic!("应为定形配方");
        };
        let mut grid = Grid::new(3, 3);
        for (i, c) in cells.iter().enumerate() {
            grid.cells.set(i, c.map(|item| ItemStack::new(item, 1)));
        }
        let made = grid.craft_once(&recipes).expect("材料齐全应能合成");
        assert_eq!(items.get(made.item).key, "press_t2");

        // 工场按内容注册表的编号运转（不含农牧包），灌料和数成品要用同一份编号。
        let (items, recipes) = mw_content::default_items().unwrap();
        let reg = registry();
        let mut ind = Industry::new(&reg).unwrap();
        // 日出后才有光：先把游戏时间推到白天，再放方块。
        ind.tick(150.0);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let put = [
            (0, "base:solar_panel_t2"),
            (1, "base:cable_t2"),
            (2, "base:press_t2"),
        ];
        for (x, name) in put {
            if wired || x != 1 {
                world.set_block(at(x), reg.lookup(name).unwrap());
            }
        }
        let events = world.drain_events();
        assert!(ind.apply(&world, &events).is_empty());
        assert!(ind.is_machine(at(2)));
        // 压板配方：每批 1 件钢锭、2500 毫秒出 1 件钢板，共灌 3 批。
        let steel = items.id("plate_steel").unwrap();
        let recipe = recipes
            .makers(steel)
            .into_iter()
            .find(|r| r.station == "press")
            .unwrap();
        let input = recipe.ingredients()[0].item.0;
        assert_eq!(recipe.ingredients()[0].count, 1);
        ind.with_machine(at(2), |m| mw_machine::ItemIo::insert(m, input, 3))
            .unwrap();
        // 三批共 7.5 秒，推进 12 秒。
        ind.tick(12.0);
        let out = ind
            .with_machine(at(2), |m| m.output.count(steel.0))
            .unwrap();
        let left = ind.with_machine(at(2), |m| m.input.count(input)).unwrap();
        (out, left)
    }

    #[test]
    fn crafted_machine_produces_after_game_time_passes() {
        assert_eq!(run(true), (3, 0));
    }

    #[test]
    fn unwired_machine_does_nothing() {
        assert_eq!(run(false), (0, 3));
    }
}

mod smelting_line {
    //! 冶炼线：洗选机、分离机、熔炉放下、接同档光伏与电缆、灌料、推进游戏时间，产出主副两种物品。
    //! 期望值由 `ore_recipes` 的表手算：洗选 3 份粉出 2 份粉与 1 份尾砂（3000 毫秒），
    //! 熔炼 3 份矿出 2 份锭与 1 份炉渣（4000 毫秒），分离 4 份尾砂出 1 份粉（5000 毫秒）。
    use mw_play::Industry;
    use mw_world::{BlockPos, BlockRegistry, Chunk, ChunkPos, Registry, World, AIR};

    #[test]
    fn the_game_catalog_carries_the_smelting_recipes() {
        // 桌面端的物品表（含库网等扩展）也带冶炼线配方与副产物物品。
        let (items, recipes) = mw_play::default_items().unwrap();
        for id in ["wash_iron", "wash_copper", "separate_iron"] {
            assert!(recipes.get(&format!("shardm_ore_{id}")).is_some(), "{id}");
        }
        assert!(items.id("tailings").is_some() && items.id("slag").is_some());
    }

    fn run(device: &str, tier: u8, input: (&str, u32), secs: f32, outs: &[&str]) -> Vec<u32> {
        // 与 Industry::new 内部的工场用同一张物品表，物品编号才一致。
        let (items, _) = mw_content::default_items().unwrap();
        let mut reg = Registry::new();
        mw_machine::register_machine_blocks(&mut reg).unwrap();
        mw_content::shard_blocks::register_shell_blocks(&mut reg).unwrap();
        let mut ind = Industry::new(&reg).unwrap();
        ind.tick(150.0);
        let mut world = World::new();
        world.insert_chunk(ChunkPos::new(0, 0, 0), Chunk::filled(AIR));
        world.drain_events();
        let at = |x| BlockPos::new(x, 1, 1);
        for (x, name) in [
            (0, format!("base:solar_panel_t{tier}")),
            (1, format!("base:cable_t{tier}")),
            (2, device.to_owned()),
        ] {
            world.set_block(at(x), reg.lookup(&name).unwrap());
        }
        let events = world.drain_events();
        assert!(ind.apply(&world, &events).is_empty());
        assert!(ind.is_machine(at(2)), "{device} 应是机器");
        let key = items.id(input.0).unwrap().0;
        ind.with_machine(at(2), |m| mw_machine::ItemIo::insert(m, key, input.1))
            .unwrap();
        ind.tick(secs);
        outs.iter()
            .map(|o| {
                let id = items.id(o).unwrap().0;
                ind.with_machine(at(2), |m| m.output.count(id)).unwrap()
            })
            .collect()
    }

    #[test]
    fn washer_makes_powder_and_tailings() {
        // 两批共 6 秒，推进 8 秒。
        let got = run(
            "base:washer_t2",
            2,
            ("iron_dust", 6),
            8.0,
            &["iron_dust", "tailings"],
        );
        assert_eq!(got, [4, 2]);
    }

    #[test]
    fn furnace_makes_ingots_and_slag() {
        let got = run(
            "base:furnace_t3",
            3,
            ("copper_ore", 3),
            6.0,
            &["copper_ingot", "slag"],
        );
        assert_eq!(got, [2, 1]);
    }

    #[test]
    fn separator_recovers_dust_from_tailings() {
        let got = run("base:separator_t3", 3, ("tailings", 4), 7.0, &["iron_dust"]);
        assert_eq!(got, [1]);
    }
}

#[test]
fn shell_machines_open_as_machines_and_pure_shells_do_not() {
    let mut g = game();
    for _ in 0..300 {
        g.frame(&mw_player::FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = g.player().body.pos;
    let base = BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    );
    let names = [
        "crusher_t3",
        "assembler_t7",
        "shell_t1",
        "port_fluid_in_t2",
        "washer_t1",
        "separator_t3",
        "furnace_t2",
        "cooler_t3",
        "port_item_in",
        "port_fluid_in_t1",
    ];
    for (i, n) in names.iter().enumerate() {
        let id = g.registry().lookup(&format!("base:{n}")).unwrap();
        g.set_block(BlockPos::new(base.x, base.y, base.z + 2 * i as i32), id);
    }
    for _ in 0..5 {
        g.frame(&mw_player::FrameInput::default(), 0.016);
    }
    let mut is = |i: i32| {
        g.industry()
            .unwrap()
            .is_machine(BlockPos::new(base.x, base.y, base.z + 2 * i))
    };
    // 高档加工机可右键开窗口；外壳只放置；二档流体入口口和一档一样是带罐的口。
    assert!(is(0) && is(1));
    assert!(!is(2) && is(3));
    // 冶炼线的洗选机、分离机与二档熔炉同样可右键开窗口。
    assert!(is(4) && is(5) && is(6));
    // 冷却器同样可右键开窗口，接冷却液与暖水管。
    assert!(is(7));
    // 冶炼结构的物料入口是无配方的缓冲机器，物品管可接（暂定）。
    assert!(is(8));
    // 一档流体入口口是带一只冷却液罐、无配方的机器（暂定），其余档位的流体口仍只是外壳。
    assert!(is(9));
}

#[test]
fn shard_items_and_machine_shells_show_chinese_names() {
    let g = game();
    let items = g.items();
    for (key, want) in [("crusher_t2", "粉碎机 T2"), ("ingot_iron", "铁锭")] {
        let id = items.id(key).unwrap_or_else(|| panic!("缺少物品 {key}"));
        let def = items.get(id);
        assert_eq!(mw_play::i18n::item_def_name(def), want, "{key}");
    }
}

#[test]
fn every_shard_item_is_registered_with_its_chinese_name() {
    let g = game();
    let items = g.items();
    let mut checked = 0;
    for i in 0..items.len() {
        let def = items.get(mw_items::ItemId(i as u32));
        if let Some(want) = mw_content::shard_names::zh_name(&def.key) {
            // 旧物品表里同键的物品由语言表命名，这里只核对分片追加的物品。
            if def.name == want {
                checked += 1;
            }
            assert!(!def.name.is_ascii(), "{} 仍是英文名 {}", def.key, def.name);
        }
    }
    assert!(checked > 700, "按名称表命名的分片物品只有 {checked} 个");
}
