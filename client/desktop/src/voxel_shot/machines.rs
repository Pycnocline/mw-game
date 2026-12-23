//! 有立体造型的机器排成一排，四个朝向各摆一台，核对占格、朝向和线框。

use mw_play::VoxelGame;
use mw_world::{BlockPos, BlockRegistry, AIR};

/// 机器和它在这一排里的横向位置，相对玩家，往南数。
const ROW: &[(&str, i32)] = &[
    ("base:press", -11),
    ("base:press_t2", -9),
    ("base:crusher", -7),
    ("base:smelting_furnace_t1", -5),
    ("base:press_t3", -2),
    ("base:press_t4", 2),
    ("base:assembler_t4", 6),
    ("base:lathe_t3", 9),
    ("base:steam_engine_t2", 13),
];

/// 开局和早期几档的机器，自西向东。
const EARLY: [(&str, i32); 8] = [
    ("wind_hub", 10),
    ("assembler", 7),
    ("assembler_t2", 5),
    ("assembler_t3", 2),
    ("alloyer_t1", -1),
    ("alloyer_t2", -3),
    ("alloyer_t3", -6),
    ("alloyer_t4", -11),
];

/// `MW_DEMO=early`：在玩家南边摆出风机、装配机和合金炉，风机脚边放一台粉碎机。
pub(super) fn early(game: &mut VoxelGame) {
    let at = yard(game, [-16, 16], 12, [-6, 14]);
    for (name, x) in EARLY {
        put(game, name, at.offset([x, 0, 7]));
    }
    put(game, "crusher", at.offset([11, 0, 7]));
}

/// 三个机械臂工位连成一线，背后贴一台控制柜、一台配电柜；`MW_BLOCKS=foundry` 换成铸造那一组。
const CELLS: &str = "assembler_t5:-14,assembler_t5:-8,assembler_t5:-2,\
    plant_control:south@12:-10,plant_power:south@12:-6";

/// 铸造线、熔化工段和真空炉，各段工序和柜子都齐。
const FOUNDRY: &str = "cast_moulder@6:-19,caster_t5:-13,cast_cooler@6:-7,cast_shaker@6:-1,\
    plant_control:south@13:-13,plant_power:south@13:-9,\
    melter_t5:6,melt_teemer@6:11,plant_control:south@14:6,plant_power:south@14:10,\
    alloyer_t5:20,vacuum_pumps@6:24,plant_control:south@13:19,plant_power:south@13:23";

/// 名字不带 `_t5` 却要五档电的机器。
const TOP: [&str; 4] = [
    "bulk_furnace",
    "bulk_drill",
    "dense_compressor",
    "star_fuel",
];

/// `MW_DEMO=assembly`：在玩家南边摆出足尺寸的机器人工位，接上电、放好料开起来。
/// `MW_BLOCKS=crusher_t5:-10,lathe_t5:6` 换成别的机器，最后一个冒号后面是主格在玩家东边几格；
/// 名字后面加 `@12` 是往南几格，不写就在前排，写了的不接电也不放料。`MW_FAR=6` 把整排再挪远几格。
pub(super) fn assembly(game: &mut VoxelGame) {
    let list = match std::env::var("MW_BLOCKS") {
        Ok(name) if name == "foundry" => FOUNDRY.into(),
        Ok(list) => list,
        Err(_) => CELLS.into(),
    };
    let far = std::env::var("MW_FAR").ok().and_then(|n| n.parse().ok());
    let at = yard(game, [-30, 30], 14, [-14, 28]);
    // 只有相机留在原地，机器整排往南挪。
    let at = at.offset([0, 0, far.unwrap_or(0)]);
    let mut homes = Vec::new();
    for (name, x) in list.split(',').filter_map(|one| one.rsplit_once(':')) {
        let Ok(x) = x.parse() else {
            eprintln!("看不懂位置 {name}:{x}");
            continue;
        };
        if let Some((name, south)) = name.split_once('@') {
            let south = south.parse().unwrap_or(6);
            put(game, name, at.offset([x, 0, south]));
            continue;
        }
        let home = at.offset([x, 0, 6]);
        put(game, name, home);
        // 创造电源默认四档，五档机器再点一下升上去；更低档的接上就会烧，只看造型。
        let top = name.ends_with("_t5") || TOP.iter().any(|t| name.starts_with(t));
        if name.starts_with("bulk_drill") {
            put(game, "ore_root_0", home.offset([0, -1, 0]));
        }
        put(game, "cable_t5", home.offset([0, 0, -1]));
        put(game, "creative_source", home.offset([1, 0, -1]));
        homes.push((home, top));
    }
    #[cfg(feature = "factory")]
    feed(game, &homes);
}

/// 每台机器选第一条配方，放进几份料；五档机器旁边的电源也调到五档。
#[cfg(feature = "factory")]
fn feed(game: &mut VoxelGame, homes: &[(BlockPos, bool)]) {
    game.frame(&Default::default(), 0.05);
    let Some(ind) = game.industry() else {
        return;
    };
    for &(home, top) in homes {
        if top {
            ind.use_block(home.offset([1, 0, -1]));
        }
        let Some(recipe) = ind.shop.recipes_at(home).first().cloned() else {
            continue;
        };
        if let Err(why) = ind.shop.set_recipe_choice(home, Some(recipe.id)) {
            eprintln!("{home:?} 没选上配方：{why}");
        }
        ind.with_machine(home, |m| {
            for (item, count) in &recipe.inputs {
                m.input.insert(*item, count * 8);
            }
            for (tank, &(fluid, ml)) in m.tanks_in.iter().zip(&recipe.fluids.inputs) {
                let mut tank = tank.write().unwrap_or_else(|e| e.into_inner());
                let _ = tank.fill(fluid, ml * 8);
            }
        });
    }
}

/// 玩家朝南看：前一排正面朝着玩家，后一排依次转向。
pub(super) fn build(game: &mut VoxelGame) {
    let at = game.player().body.pos.floor().as_ivec3();
    let stone = game.registry().lookup("base:stone");
    for x in -14..=16 {
        for z in 0..=16 {
            for y in -1..=6 {
                let id = if y < 0 { stone } else { None };
                let pos = BlockPos::new(at.x + x, at.y + y, at.z + z);
                game.set_block(pos, id.unwrap_or(AIR));
            }
        }
    }
    for (i, (name, x)) in ROW.iter().enumerate() {
        let Some(id) = game.registry().lookup(name) else {
            eprintln!("没有方块 {name}");
            continue;
        };
        game.set_block(BlockPos::new(at.x + x, at.y, at.z + 7), id);
        let turned = game.registry().variant(id, (i % 3 + 1) as u8);
        let pos = BlockPos::new(at.x + x, at.y, at.z + 13);
        game.set_block(pos, turned.unwrap_or(id));
    }
}

/// 足尺寸压板线的各件和它们离加热炉主格几格。
const LINE: [(&str, i32); 6] = [
    ("mill_furnace", 0),
    ("mill_stand", 13),
    ("press_t5", 19),
    ("mill_stand", 25),
    ("mill_cooling", 34),
    ("mill_coiler", 49),
];

/// 足尺寸钢铁厂的组件和主格离玩家往东、往南几格，自西向东。
const WORKS: [(&str, [i32; 2]); 14] = [
    ("works_coke_oven", [-62, 8]),
    ("works_coke_oven", [-52, 8]),
    ("works_coke_oven", [-42, 8]),
    ("works_hot_stove", [-29, 11]),
    ("works_hot_stove", [-22, 11]),
    ("works_hot_stove", [-15, 11]),
    ("works_casting_house", [-4, 8]),
    ("works_blast_furnace", [-4, 14]),
    ("works_skip_hoist", [11, 19]),
    ("works_dust_catcher", [7, 24]),
    ("works_converter", [28, 8]),
    ("works_ladle_furnace", [40, 8]),
    ("works_slab_caster", [54, 8]),
    ("works_slab_cutter", [74, 8]),
];

/// 玩家脚下铺一片水泥地，把上面清空。范围是相对玩家的东西、上、南北格数。
fn yard(game: &mut VoxelGame, xs: [i32; 2], high: i32, zs: [i32; 2]) -> BlockPos {
    let at = game.player().body.pos.floor().as_ivec3();
    let find = |name| game.registry().lookup(name);
    let floor = find("base:concrete").or_else(|| find("base:stone"));
    for x in xs[0]..=xs[1] {
        for z in zs[0]..=zs[1] {
            for y in -1..=high {
                let block = if y < 0 { floor } else { None };
                let pos = BlockPos::new(at.x + x, at.y + y, at.z + z);
                game.set_block(pos, block.unwrap_or(AIR));
            }
        }
    }
    BlockPos::new(at.x, at.y, at.z)
}

/// 摆上一台，没有这种方块就说一声。
fn put(game: &mut VoxelGame, name: &str, pos: BlockPos) {
    match game.registry().lookup(&format!("base:{name}")) {
        Some(id) => drop(game.set_block(pos, id)),
        None => eprintln!("没有方块 {name}"),
    }
}

/// `MW_DEMO=steelworks`：在玩家南边摆出足尺寸钢铁厂的全部组件，该挨着的都挨着。
pub(super) fn steelworks(game: &mut VoxelGame) {
    let at = yard(game, [-72, 88], 34, [-20, 34]);
    for (name, [x, z]) in WORKS {
        put(game, name, at.offset([x, 0, z]));
    }
}

/// `MW_DEMO=plate_line`：在玩家南边铺一片水泥地，摆一条三台机架的压板线，接上电、放好料开起来。
pub(super) fn plate_line(game: &mut VoxelGame) {
    let at = yard(game, [-34, 44], 18, [-14, 40]);
    let home = at.offset([-24, 0, 8]);
    // 每件走道下面正中有个接线柜，电接在卷取机的柜子上。
    let end = home.offset([49, 0, -1]);
    let pieces = LINE.map(|(name, x)| (name, home.offset([x, 0, 0])));
    let power = [
        ("cable_t5", end),
        ("creative_source", end.offset([1, 0, 0])),
    ];
    let cabinets = [
        ("plant_control:south", home.offset([-1, 0, 14])),
        ("plant_power:south", home.offset([2, 0, 14])),
    ];
    for (name, pos) in pieces.into_iter().chain(cabinets).chain(power) {
        put(game, name, pos);
    }
    #[cfg(feature = "factory")]
    start(game, home.offset([19, 0, 0]), end.offset([1, 0, 0]));
}

/// 给主机架放好料、选好配方，把电源调到五档。
#[cfg(feature = "factory")]
fn start(game: &mut VoxelGame, press: BlockPos, source: BlockPos) {
    game.frame(&Default::default(), 0.05);
    let Some(ind) = game.industry() else {
        return;
    };
    // 创造电源默认四档，点一下升到五档。
    ind.use_block(source);
    let item = |key: &str| ind.items().id(key).map(|i| i.0);
    if let (Some(ingot), Some(plate)) = (item("iron_ingot"), item("iron_plate")) {
        let recipes = ind.shop.recipes_at(press);
        let rolls = recipes.iter().find(|r| r.outputs[0].0 == plate);
        if let Err(why) = ind.shop.set_recipe_choice(press, rolls.map(|r| r.id)) {
            eprintln!("压板线没选上配方：{why}");
        }
        ind.with_machine(press, |m| m.input.insert(ingot, 512));
    }
}
