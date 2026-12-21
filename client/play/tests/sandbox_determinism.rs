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
    // 工具与装备后期分组再加 46 个分片物品与 91 个占位方块放置物品；战斗包先装入时已有同名的骨头，分片不再重复追加，故战斗开启时少 1。
    // 后期分组新增物品 245（56 个分片物品、145 个机器壳放置物品、44 个物流占位方块放置物品），配方新增 145 条机器壳暂定装配机配方（推导见 mw-content 的 legacy_catalog 测试）。
    // 物品：旧表 356，分片 507+13（含洁净车间）减 10 个与旧表重复的别名，加机器壳 225+6+1（含手摇发电机）、物流方块 46、热锭 2 共 790；
    // 配方：旧表 264，分片徒手 30、机器 251，机器壳暂定合成 225+6，冶炼线暂定机器配方 5（洗选 2、分离 1、熔炼 2），洁净车间配方 8；分片接在玩法包之后。
    assert_eq!(
        a.items().len(),
        356 + 790
            + 245
            + 45
            + 46
            + 91
            + 3 * usize::from(farm)
            + 5 * usize::from(husb)
            + 3 * usize::from(comb)
            - usize::from(comb)
    );
    let packs = 2 * usize::from(farm) + 3 * usize::from(husb) + 2 * usize::from(comb);
    assert_eq!(
        a.recipes().all().len(),
        264 + 30 + 251 + (225 + 6 + 1 + 145) + 5 + 8 + packs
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
