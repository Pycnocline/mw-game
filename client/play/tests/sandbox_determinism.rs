//! 默认特性下同种子行为一致、登记过的物品与配方都装进了游戏。从 `sandbox_acceptance.rs` 拆出以守单文件行数上限。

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

/// 每个工位做每种成品各有几条配方。配方编号会随插入变动，所以按工位和成品认。
#[cfg(all(feature = "factory", feature = "vault"))]
fn recipe_tally(
    items: &mw_items::ItemRegistry,
    recipes: &mw_items::RecipeRegistry,
) -> std::collections::BTreeMap<String, usize> {
    let mut out = std::collections::BTreeMap::new();
    for r in recipes.all() {
        let line = format!("{} {}", r.station, items.get(r.output.item).key);
        *out.entry(line).or_default() += 1;
    }
    out
}

#[cfg(all(feature = "factory", feature = "vault"))]
#[test]
fn default_features_preserve_deterministic_seed_behavior() {
    let mut a = VoxelGame::new(7, cfg()).unwrap();
    let mut b = VoxelGame::new(7, cfg()).unwrap();
    // 物品和配方随时会加，这里不写总数。底座与内容包里的每一件都要装进游戏，
    // 各包另加的由 known_names.txt 防误删，加物品或配方不用改它。
    let keys = |g: &VoxelGame| -> Vec<String> {
        let items = g.items();
        items.ids().map(|id| items.get(id).key.clone()).collect()
    };
    let ids =
        |g: &VoxelGame| -> Vec<String> { g.recipes().all().iter().map(|r| r.id.clone()).collect() };
    assert_eq!(keys(&a), keys(&b));
    assert_eq!(ids(&a), ids(&b));
    let (items, recipes) = mw_content::default_items().unwrap();
    let lost: Vec<_> = items
        .ids()
        .map(|id| items.get(id).key.as_str())
        .filter(|k| a.items().id(k).is_none())
        .collect();
    assert!(lost.is_empty(), "物品没有装进游戏：{lost:?}");
    let tally = recipe_tally(a.items(), a.recipes());
    let lost: Vec<_> = recipe_tally(&items, &recipes)
        .into_iter()
        .filter(|(what, n)| tally.get(what).is_none_or(|have| have < n))
        .collect();
    assert!(lost.is_empty(), "配方没有装进游戏：{lost:?}");
    #[cfg(all(feature = "farm", feature = "husbandry", feature = "combat"))]
    for line in include_str!("known_names.txt").lines() {
        let there = match line.split(' ').collect::<Vec<_>>()[..] {
            ["item", key] => a.items().id(key).is_some(),
            ["recipe", station, output, n] => tally
                .get(&format!("{station} {output}"))
                .is_some_and(|have| *have >= n.parse().unwrap()),
            _ => panic!("看不懂的一行：{line}"),
        };
        assert!(there, "游戏里不见了：{line}");
    }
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
