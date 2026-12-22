//! 默认特性下同种子行为一致、物品与配方数量核对。从 `sandbox_acceptance.rs` 拆出以守单文件行数上限。

use mw_play::{PackConfig, VoxelGame};
use mw_player::FrameInput;
use mw_stream::StreamConfig;
use mw_world::{BlockPos, BlockRegistry};

fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

fn settle(game: &mut VoxelGame) -> BlockPos {
    for _ in 0..300 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    let f = game.player().body.pos;
    BlockPos::new(
        f.x.floor() as i32 + 2,
        f.y.floor() as i32 + 3,
        f.z.floor() as i32,
    )
}

#[cfg(all(feature = "factory", feature = "vault"))]
#[test]
fn default_features_preserve_deterministic_seed_behavior() {
    let mut a = VoxelGame::new(7, cfg()).unwrap();
    let mut b = VoxelGame::new(7, cfg()).unwrap();
    let (farm, husb, comb) = (
        cfg!(feature = "farm"),
        cfg!(feature = "husbandry"),
        cfg!(feature = "combat"),
    );
    // 后期分组新增物品 245（56 个分片物品、145 个机器壳放置物品、44 个物流占位方块放置物品），配方新增 145 条机器壳暂定装配机配方（推导见 mw-content 的 legacy_catalog 测试）。
    // 终局与魔法分组再加：item 条目 98+180，block 条目的放置物品 149+126（魔法 block 129 减去玩法模块声明的 3 个）（推导见 mw-content 的 legacy_catalog 测试），都没有配方。
    // 末尾 2 是工厂控制器与控制线缆。
    const EXTRA: usize = (98 + 180) + (149 + 126) + 2;

    // 物品：旧表 357（含联动件），分片 507+13（含洁净车间）减 10 个与旧表重复的别名，加机器壳 225+6+1（含手摇发电机）、物流方块 51、热锭 2 共 795；生物类后期分组另加分片物品 223 与占位方块 54（场地 23、机器 31）。
    // 生物类首期 14 个分组另加分片物品 189（194 减归属玩法包的 5 个）与占位方块 91（93 减归属玩法包的 2 个）的放置物品。
    // 配方：旧表 264，分片徒手 30、机器 251，机器壳暂定合成 225+6，冶炼线暂定机器配方 5（洗选 2、分离 1、熔炼 2），洁净车间配方 8；分片接在玩法包之后。
    // 底座物品与配方按主题文件里的实际条数算，加底座物品不用改这里（清单由 mw-sandbox 的 themes 测试核对）。
    let (base_items, base_recipes) = mw_sandbox::builtin().unwrap();
    // 与底座物品同名的物流占位方块由底座登记，分片不再追加放置物品。
    let taken = mw_content::logistics_blocks::logistics_blocks()
        .iter()
        .filter(|b| base_items.id(&b.key).is_some())
        .count();
    assert_eq!(
        a.items().len(),
        // 旧表 357 里有 89 个底座物品，换成现在的底座条数。
        357 - 89 + base_items.len() - taken
            + 795
            + 3 // 三档批量钻机。
            + 5 // 池式大堆芯的控制器与燃料格架、整机汽轮机组与乏燃料水池的控制器、冷却燃料棒。
            + 4 // 三档并行熔炉与机壳。
            + 3 // 终局提量的核架、核块、核阵。
            + 4 // 压板线的机架、加热炉、冷却段、卷取机。
            + 5 // 足尺寸钢铁厂的高炉、热风炉组、转炉、连铸机、焦炉组。
            + 4 // 传动轴、齿轮箱、传送带、机械臂。
            + 6 // 六种整车。
            + 1 // 机房产出的算力单元
            + 5 // 远行舱部件
            // 通用机柜与 22 种插槽部件（方块状态包，工厂开关带它）。
            + 23
            // 库网五至七级组件与盘、巨库方块。
            + 15
            // 农耕包的堆肥和四种树苗。
            + 5 * usize::from(farm)
            + 245
            + 45
            + 107
            + 46
            + 49
            + 91
            + 54
            + 91
            + 3 // 缓冲箱 t0 至 t3 接进运转后新增的放置物品（见 mw-content 的 shard_items 测试）
            + 223 // 生物类后期分组的分片物品（11 个分组 item 条目合计 17+20+30+30+25+12+15+20+30+18+6）
            + 189 // 生物类首期 14 个分组的分片物品（item 条目合计，减去归属玩法包的 5 个）
            + EXTRA
            + 21 // 晶圆厂房：厂房方块 28 个，减旧洁净舱控制器 4 个、洁净室蓝图 1 个、五代晶片与芯片 2 个。
            + 15 + 11 // 芯片工序：设备与终端 15 个，中间品与成品芯片 11 种。
            + 1 // 同频箱单独追加一个放置物品，配方数不变。
            + 1 // 监控探头的放置物品（方块状态包）
            + 2 // 指挥台与工程仓的放置物品（方块状态包）
            + 10 // 载具部件的放置物品（方块状态包）
            + 1 // 玄武岩粉（终局配方登记的新物品）
            + 3 // 空电池一至三级（充电垫配方的输入）
            // 农耕含面包，畜牧含生肉和煎蛋。
            + 4 * usize::from(farm)
            + 7 * usize::from(husb)
            + 3 * usize::from(comb)
            - usize::from(comb) // 战斗包先装入骨头，同名分片物品不再追加
    );
    // 另加合金炉的 5 条暂定合金配方：青铜、黄铜、琥珀金、镍铬、焊料（#1580，每种一条），与战斗包无关：去掉战斗包重算（farm、husbandry 共 5 个包配方），总数 935 + 5 + 5 = 945，开战斗包只多 2 个包配方。
    let packs = 4 * usize::from(farm) + 5 * usize::from(husb) + 2 * usize::from(comb);
    assert_eq!(
        a.recipes().all().len(),
        // 旧表 264 里有 26 条底座配方和 1 条已被底座配方取代的铁板桶配方，换成现在的底座条数。
        264 - 27 + base_recipes.all().len()
            + 30
            + 15 // 库网五至七级组件与盘、巨库方块的配方。
            + 4 // 传动轴、齿轮箱、传送带、机械臂。
            + 251
            // 原料来源的暂定配方 13 条，见 source_recipes。
            + 13
            // 二至六档机壳改走流体配方（不在本表）：各少装配机与组件线两条。
            - 5 * 2
            + (225 + 6 + 1 + 145)
            + 5
            + 4
            + 5
            + 63
            + (15 + 5 + 3 + 3)
            + 14
            + 8
            + 1
            // 熔星炉部件和区域取芯钻的生存配方，每条都装进游戏由 star_forge_recipes 逐条核对。
            + mw_content::endgame_forge_recipes::FORGE_RECIPES.len()
            + 27 // 解析炉部件：控制器 4、壳与能量口各 5、口 4、三种环各 3
            + 4 // 充电垫配方（一档 1、三档 3）
            + 28 // 魔法生存配方（mw-packs 的 magic_recipes.json）
            + 2 // 控制器、控制线缆的暂定合成配方
            + (4 * 7 * 2 + 1) // 四种组件七档的装配机与组件线配方，再加首件菌种样本
            + 4 // 线缆钳、空电池、一型与二型区域建造器的暂定配方
            + 23 // 通用机柜与 22 种部件的暂定配方
            + 1 // 换算抽屉的暂定合成配方
            + 28 - 4 - 4 // 晶圆厂房：厂房方块壳配方 28 条，减旧控制器壳配方 4 条与单方块切片配方 4 条
            + 15 + 3 // 芯片工序 15 个方块的壳配方，五至七档用成品芯片装控制板各一条
            + 10 // 载具部件的暂定配方
            - 1 // 创造电源只给创造背包，没有合成配方（机器壳暂定配方 225+6+1+145 里本含一条）
            + 2 // 指挥台与工程仓的暂定配方
            + 2 // 联动件的工作台与装配机配方
            + 5 // 远行舱部件的工作台配方
            + 13 // 批量钻机 3、并行熔炉与机壳 4、终局提量 6 条装配配方
            + 4 // 压板线的机架、加热炉、冷却段、卷取机，各一条暂定配方
            + 5 // 足尺寸钢铁厂五台设备，各一条暂定配方
            + 4 // 池式大堆芯的控制器与燃料格架、整机汽轮机组与乏燃料水池的控制器，各一条暂定配方
            + 3 // 裂变燃料：铀、新燃料棒、回收铀
            + packs // 1 为监控探头的暂定配方； 63 为回收机拆解配方（21 种材料各板、齿轮、杆三种）；洁净车间只剩 4 条切片配方（制芯片改走化工表）；14 为蜂巢离心配方（分片 17 条，乳白、油润、酒香三条产出未登记）；8 为农业物品机器配方（锯木台 2、晾晒架 2、纺车 3、织机 1）；33 为终局机器 22（致密核 13、星核燃料 1、粉碎玄武岩 1、批量钻机 3、并行熔炉 4）、铸造控制器 5、混合 3、离心分离 3 条暂定配方（按配方编号前缀 shardm_endgame、shardm_foundry、shardm_mix、shardm_unmix 统计）
    );
    assert_eq!(a.registry().len(), b.registry().len());
    assert_eq!(a.player().body.pos, b.player().body.pos);
    let pa = settle(&mut a);
    let pb = settle(&mut b);
    assert_eq!(pa, pb);
    assert_eq!(
        a.block(pa.offset([0, -4, 0])),
        b.block(pb.offset([0, -4, 0]))
    );
    assert!(a.industry().is_some());
    assert!(a.vault().is_some());

    let mut sandbox = VoxelGame::open_with_packs(
        &Default::default(),
        None,
        7,
        cfg(),
        Default::default(),
        PackConfig::sandbox_only(),
    )
    .unwrap();
    assert!(sandbox.industry().is_none());
    assert!(sandbox.vault().is_none());
    assert!(sandbox.conduits().is_none());
}
