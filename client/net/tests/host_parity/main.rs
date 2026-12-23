//! 同一串玩家操作分别在旧单机和进程内服务上跑，比较看到的方块和背包（#3049）。
//!
//! 加一项玩法就在 `scripts.rs` 里加一段脚本和一个同名测试。脚本只能用 [`Side`] 的公开动作，
//! 这样两边收到的输入一样。两种宿主本来就故意不同的地方，写在脚本旁边。
mod hosted;
mod scripts;
mod side;

use side::{Seen, Side};

/// 两边各跑一遍，观察记录逐条相同。
fn same(script: fn(&mut Side) -> Seen) {
    let tmp = tempfile::tempdir().unwrap();
    let world = |name: &str| {
        let dir = tmp.path().join(name);
        mw_network::authority::create_world(&dir, side::SEED).unwrap();
        dir
    };
    let single = script(&mut Side::single(world("single")));
    let hosted = script(&mut Side::hosted(world("hosted")));
    assert_eq!(hosted, single, "左是进程内服务，右是旧单机");
}

macro_rules! parity {
    ($($name:ident),* $(,)?) => {$(
        #[test]
        fn $name() {
            same(scripts::$name);
        }
    )*};
}

parity!(
    digging_a_block_collects_it,
    placing_a_block_uses_one,
    two_slabs_make_a_block,
    a_door_is_placed_and_opened,
    a_bucket_scoops_and_pours,
    a_torch_goes_on_the_floor,
    stairs_face_the_player,
    a_drawer_uses_a_depth_kit,
    a_bed_takes_two_cells,
    mining_stone_with_a_pickaxe,
    a_broken_door_comes_back,
    sand_falls_when_its_support_goes,
    tilling_and_sowing,
    a_campfire_takes_ore,
);
