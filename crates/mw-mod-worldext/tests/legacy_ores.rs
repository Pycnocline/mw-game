//! 固定旧桌面档的四个完整区块，逐格核对跨界的两种矿团与围岩。
//! 3 种储块插在箱子之后，矿石方块编号相应顺移 3。
//! 新增生态方块后编号再顺移（正式版前不保存档兼容）：矿石 +17，深层岩 +5；碎石方块再插一位，矿石顺移 1；遗迹宝箱再顺移 1。
//! 机器有了立体造型，矿石前面多出 195 个共用占位格（7×7×4 去掉主格自己）和 3 台机器各 3 个朝向，再顺移 204。
//! 传动轴、齿轮箱再顺移 2；传送带、机械臂各四个朝向再顺移 8；采石机再顺移 4。
//! 一档装配机有了立体造型，它的 3 个朝向登记在矿石前面，再顺移 3。
//! 一档车床、拉丝机和成型机也有了立体造型，各多 3 个朝向，再顺移 9。
//! 远外域矿床 4 种登记在地形段末尾：桌面档矿石顺移 4；扩展档本来就登记了其中 3 种，只顺移 1。
//! 遗迹档案柜也接在地形段末尾，再顺移 1；扩展档摘要随编号变，已核对把新编号之后的值减 1 即回到原摘要。
//! 积雪薄层也登记在地形段末尾，矿石与扩展档摘要再变一次（核对方法同上）。

use mw_mod_worldext::{Generators, EXTENDED, LEGACY};
use mw_world::{BlockId, BlockPos, BlockRegistry, Registry};
use mw_worldgen::{digest, rare_ore::RareOre};

const SEED: i64 = -173;
const NORMAL: &str = "base:vault_ore_resonite";
const CHARGED: &str = "base:vault_ore_resonite_charged";

#[test]
fn desktop_ore_order_and_parameters_match_existing_worlds() {
    assert!(mw_vault::vault_ores(&Registry::new()).is_err());
    let gen = Generators::for_host(SEED, Some(""), &[]).unwrap();
    assert_eq!(gen.blocks().lookup(NORMAL), Some(BlockId(509)));
    assert_eq!(gen.blocks().lookup(CHARGED), Some(BlockId(510)));
    let world = gen.region(LEGACY, "home").unwrap();
    assert_eq!(
        world.palette.rare,
        [
            RareOre {
                block: BlockId(509),
                y_min: 8,
                y_max: 44,
                permille: 90,
                radius: 2,
            },
            RareOre {
                block: BlockId(510),
                y_min: 4,
                y_max: 22,
                permille: 25,
                radius: 2,
            },
        ]
    );
}

#[test]
fn desktop_matches_old_chunks_on_both_sides_of_each_seam() {
    let gen = Generators::for_host(SEED, Some(""), &[]).unwrap();
    for (seam, ore, west, east) in [
        (
            BlockPos::new(-337, 11, 38),
            BlockId(509),
            NORMAL_WEST,
            NORMAL_EAST,
        ),
        (
            BlockPos::new(111, 11, 247),
            BlockId(510),
            CHARGED_WEST,
            CHARGED_EAST,
        ),
    ] {
        let other = seam.offset([1, 0, 0]);
        assert_ne!(seam.chunk(), other.chunk());
        for (point, runs) in [(seam, west), (other, east)] {
            let pos = point.chunk();
            let chunk = gen.load_or_generate(LEGACY, "home", pos, None).unwrap();
            assert_eq!(chunk.get(point.local()), ore);
            let mut expected = runs
                .iter()
                .flat_map(|&(n, id)| std::iter::repeat_n(BlockId(id), n));
            for (local, actual) in chunk.iter() {
                assert_eq!(expected.next(), Some(actual), "{pos:?} {local:?}");
            }
            assert_eq!(expected.next(), None);
        }
    }
}

#[test]
fn extended_host_keeps_late_device_registration_and_its_own_ores() {
    let gen = Generators::for_host(SEED, None, &[]).unwrap();
    assert_eq!(gen.blocks().lookup(NORMAL), Some(BlockId(535)));
    assert_eq!(gen.blocks().lookup(CHARGED), Some(BlockId(536)));
    let pos = BlockPos::new(111, 11, 247).chunk();
    for (version, expected) in [
        (LEGACY, 11_475_753_323_110_819_245),
        (EXTENDED, 3_144_020_266_904_081_877),
    ] {
        assert!(gen.region(version, "home").unwrap().palette.rare.is_empty());
        let chunk = gen.load_or_generate(version, "home", pos, None).unwrap();
        assert_eq!(digest(&chunk), expected);
    }
}

// 来源为 3653bfa 的 Generators::for_host(-173, Some(""), &[])。
// 以 LEGACY 生成 home 的区块，按 Chunk::iter 顺序将相邻同值格记作（格数，方块编号）。
// 每个区块展开后恰为 4096 格。未启用桌面覆盖的两个摘要也取自同一提交。
const NORMAL_WEST: &[(usize, u32)] = &[
    (256, 18),
    (1303, 66),
    (1, 26),
    (449, 66),
    (1, 26),
    (405, 66),
    (1, 509),
    (239, 66),
    (1, 509),
    (14, 66),
    (2, 509),
    (223, 66),
    (1, 509),
    (14, 66),
    (2, 509),
    (14, 66),
    (2, 509),
    (14, 66),
    (2, 509),
    (15, 66),
    (1, 509),
    (223, 66),
    (1, 509),
    (843, 66),
    (1, 26),
    (68, 66),
];

const NORMAL_EAST: &[(usize, u32)] = &[
    (256, 18),
    (2384, 66),
    (1, 509),
    (31, 66),
    (1, 509),
    (239, 66),
    (1, 509),
    (15, 66),
    (1, 509),
    (248, 66),
    (1, 26),
    (680, 66),
    (1, 26),
    (16, 66),
    (1, 26),
    (220, 66),
];

const CHARGED_WEST: &[(usize, u32)] = &[
    (256, 18),
    (1173, 66),
    (1, 26),
    (1001, 66),
    (1, 510),
    (254, 66),
    (2, 510),
    (14, 66),
    (1, 510),
    (68, 66),
    (1, 26),
    (139, 66),
    (1, 510),
    (14, 66),
    (2, 510),
    (13, 66),
    (3, 510),
    (14, 66),
    (2, 510),
    (137, 66),
    (1, 26),
    (84, 66),
    (2, 510),
    (15, 66),
    (1, 510),
    (255, 66),
    (1, 510),
    (640, 66),
];

const CHARGED_EAST: &[(usize, u32)] = &[
    (256, 18),
    (1804, 66),
    (1, 26),
    (627, 66),
    (1, 510),
    (4, 66),
    (1, 26),
    (218, 66),
    (1, 510),
    (15, 66),
    (2, 510),
    (14, 66),
    (1, 510),
    (223, 66),
    (1, 510),
    (15, 66),
    (1, 510),
    (674, 66),
    (1, 26),
    (236, 66),
];
