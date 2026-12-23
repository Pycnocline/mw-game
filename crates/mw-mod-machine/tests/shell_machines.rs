//! 机器壳端到端：合成高档机器，放下，接上同档光伏与电缆，灌料，推进游戏时间后有产出。
//! 期望值由配方表里的输入、产出和工时推导，不取自被测实现的输出。

use mw_content::default_items;
use mw_content::shard_blocks::register_shell_blocks;
use mw_items::{Grid, ItemRegistry, ItemStack, Kind, RecipeRegistry};
use mw_machine::{register_machine_blocks, ItemIo};
use mw_mod_machine::Workshop;
use mw_world::{BlockPos, BlockRegistry, Chunk, Registry, World, AIR};

fn blocks() -> Registry {
    let mut reg = Registry::new();
    register_machine_blocks(&mut reg).unwrap();
    register_shell_blocks(&mut reg).unwrap();
    // 终局包的两台配方机器（致密压缩机、星核燃料合成器）也在机器壳映射里，方块来自终局分片。
    mw_content::shard_extra::register_extra_blocks(
        &mut reg,
        mw_content::shard_items::ENDGAME_GROUPS,
    )
    .unwrap();
    // 一档离心机（蜂巢离心）的方块来自生物分组，由物流占位方块表登记。
    mw_content::logistics_blocks::register_logistics_blocks(&mut reg).unwrap();
    reg
}

/// 按配方的格子摆满工作台并取走成品。
fn craft(items: &ItemRegistry, recipes: &RecipeRegistry, recipe: &str) -> ItemStack {
    let r = recipes.get(recipe).unwrap();
    let Kind::Shaped { w, h, cells } = &r.kind else {
        panic!("{recipe} 不是定形配方");
    };
    assert_eq!((*w, *h), (3, 3));
    let mut grid = Grid::new(3, 3);
    for (i, c) in cells.iter().enumerate() {
        grid.cells.set(i, c.map(|item| ItemStack::new(item, 1)));
    }
    let out = grid.craft_once(recipes).expect("材料齐全应能合成");
    assert_eq!(
        items.get(out.item).key,
        recipe.trim_start_matches("shardm_shell_")
    );
    out
}

const NOON_MS: u64 = 200_000;

/// 世界：同档光伏、二档电缆、被测机器依次相邻，返回工场和机器位置。
fn place(device: &str, wired: bool) -> (Workshop, World, BlockPos) {
    let reg = blocks();
    let mut shop = Workshop::new(&reg).unwrap();
    // 日出之后才有光，先把工场推进到正午区间再放方块。
    shop.advance(NOON_MS).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    let put = [
        (0, "base:solar_panel_t2"),
        (1, "base:cable_t2"),
        (2, device),
    ];
    for (x, name) in put {
        if wired || x != 1 {
            world.set_block(BlockPos::new(x, 1, 1), reg.lookup(name).unwrap());
        }
    }
    let events = world.drain_events();
    assert!(shop.factory.on_events(&world, &events).is_empty());
    (shop, world, BlockPos::new(2, 1, 1))
}

fn run_press(wired: bool) -> (u32, u32) {
    let (items, recipes) = default_items().unwrap();
    // 合成：上一档压板机加零件，在工作台做出二档压板机。
    let out = craft(&items, &recipes, "shardm_shell_press_t2");
    assert_eq!(
        (items.get(out.item).key.as_str(), out.count),
        ("press_t2", 1)
    );
    // 取一条压板配方：1 件原料 2500 毫秒出 1 件板，由配方表给出。
    let steel = items.id("plate_steel").unwrap();
    let recipe = recipes
        .makers(steel)
        .into_iter()
        .find(|r| r.station == "press")
        .expect("压板配方");
    assert_eq!(recipe.station, "press");
    let Kind::Process {
        inputs, time_ms, ..
    } = &recipe.kind
    else {
        panic!("压板配方应为加工配方");
    };
    assert_eq!((inputs.len(), inputs[0].count, *time_ms), (1, 1, 2500));
    let (input, product) = (inputs[0].item.0, recipe.output.item.0);

    let (mut shop, _world, spot) = place("base:press_t2", wired);
    assert!(shop.is_machine(spot), "放下后应登记为机器");
    assert_eq!(shop.with_machine(spot, |m| m.insert(input, 4)), Some(4));
    // 四批各 2500 毫秒，共 10 秒；多留 5 秒余量。
    shop.advance(15_000).unwrap();
    let made = shop
        .with_machine(spot, |m| m.output.count(product))
        .unwrap();
    let left = shop.with_machine(spot, |m| m.input.count(input)).unwrap();
    (made, left)
}

#[test]
fn a_crafted_tier_two_press_runs_on_a_tier_two_solar_line() {
    let (made, left) = run_press(true);
    assert_eq!((made, left), (4, 0), "四件原料应压成四件板");
}

#[test]
fn without_the_cable_the_same_machine_stays_idle() {
    let (made, left) = run_press(false);
    assert_eq!((made, left), (0, 4), "没有接线不应开工");
}

#[test]
fn shells_without_behavior_are_placed_but_not_machines() {
    let reg = blocks();
    let shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    world.insert_chunk(BlockPos::new(0, 1, 1).chunk(), Chunk::filled(AIR));
    world.drain_events();
    let spot = BlockPos::new(3, 1, 1);
    world.set_block(spot, reg.lookup("base:shell_t1").unwrap());
    let mut shop = shop;
    let events = world.drain_events();
    shop.factory.on_events(&world, &events);
    assert!(!shop.is_machine(spot), "外壳只是放置，没有机器行为");
}

#[test]
fn every_mapped_shell_becomes_a_machine_or_a_power_terminal() {
    let reg = blocks();
    let mut shop = Workshop::new(&reg).unwrap();
    let mut world = World::new();
    let home = BlockPos::new(8, 1, 1);
    for x in -1..=1 {
        world.insert_chunk(home.offset([16 * x, 0, 0]).chunk(), Chunk::filled(AIR));
    }
    world.drain_events();
    let keys = mw_content::shard_items::mapped_shell_keys();
    // 主线基线 40 + 4 + 5 = 49（40 台加工机与电力端子，4 台洁净车间，5 台装配线），
    // 本分支增量为冷却器 2 至 4 档 3 台，再加物料入口、出料口、一档流体入口、耗材口与排放口 5 个，共 57。
    // 再加合金炉 1 至 5 档 5 台，回收机 2 至 5 档 4 台，混合机与离心机 2 至 4 档各 3 台共 6 台，终局三台（致密压缩机、星核燃料合成器、微粒收集器）与三档批量钻机。
    // 再加一档离心机 1 台（蜂巢离心）；并行结构控制器 10 台（成型族、选矿族各 2 至 6 档）。最后的 7 是厂房流体出料口 1 至 7 档。
    assert_eq!(
        keys.len(),
        40 + 3 + 5 + 5 + 5 + 4 + 6 + 3 + 1 + 4 + 2 + 10 + 5 + 6 + 6 + 3 + 3 + 3 + 3 + 1 + 7
            // 催化液调配器、再生槽与催化熔炉的四个物料口
            + 6
    );
    // 高档整机一台就有十几格宽，逐台放下、看过再拆掉，互不相占。
    let mut machines = 0;
    for key in &keys {
        for block in [reg.lookup(&format!("base:{key}")).unwrap(), AIR] {
            world.set_block(home, block);
            let events = world.drain_events();
            shop.factory.on_events(&world, &events);
            machines += usize::from(block != AIR && shop.is_machine(home));
        }
    }
    // 加工机 20 台、冶炼线 10 台（洗选 4、分离 4、熔炉 2）、冷却器 3 台与装配机 6 台是机器，
    // 再加装配线 5 台与口 5 个（物料入口、出料口、流体入口、耗材口、排放口）；电池 2 块、光伏 2 块是电力端子。
    // 合金炉 5 台、回收机 4 台、混合机与离心机共 6 台、终局三台与批量钻机三档也是机器。
    // 再加一档离心机 1 台。
    // 农业物品机器 4 台（锯木台、晾晒架、纺车、织机）。
    // 充电垫 2 台（一档、三档）。
    // 恒星熔炉的燃料口、入料口、热锭口 3 台。
    assert_eq!(
        machines,
        36 + 3 + 5 + 5 + 5 + 4 + 6 + 3 + 1 + 4 + 2 + 10 + 5 + 6 + 6 + 3 + 3 + 3 + 3 + 1 + 7
            // 催化液调配器、再生槽与催化熔炉的四个物料口
            + 6
    );
}
