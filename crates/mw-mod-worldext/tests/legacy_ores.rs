//! 固定旧桌面档的四个完整区块，逐格核对跨界的两种矿团与围岩。
//! 3 种储块插在箱子之后，矿石方块编号相应顺移 3。
//! 新增生态方块后编号再顺移（正式版前不保存档兼容）：矿石 +16，深层岩 +4；碎石方块再插一位，矿石顺移 1。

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
    assert_eq!(gen.blocks().lookup(NORMAL), Some(BlockId(271)));
    assert_eq!(gen.blocks().lookup(CHARGED), Some(BlockId(272)));
    let world = gen.region(LEGACY, "home").unwrap();
    assert_eq!(
        world.palette.rare,
        [
            RareOre {
                block: BlockId(271),
                y_min: 8,
                y_max: 44,
                permille: 90,
                radius: 2,
            },
            RareOre {
                block: BlockId(272),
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
            BlockId(271),
            NORMAL_WEST,
            NORMAL_EAST,
        ),
        (
            BlockPos::new(111, 11, 247),
            BlockId(272),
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
    assert_eq!(gen.blocks().lookup(NORMAL), Some(BlockId(300)));
    assert_eq!(gen.blocks().lookup(CHARGED), Some(BlockId(301)));
    let pos = BlockPos::new(111, 11, 247).chunk();
    for (version, expected) in [
        (LEGACY, 10_445_465_293_858_183_076),
        (EXTENDED, 11_460_226_791_286_881_492),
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
    (1303, 65),
    (1, 26),
    (449, 65),
    (1, 26),
    (405, 65),
    (1, 271),
    (239, 65),
    (1, 271),
    (14, 65),
    (2, 271),
    (223, 65),
    (1, 271),
    (14, 65),
    (2, 271),
    (14, 65),
    (2, 271),
    (14, 65),
    (2, 271),
    (15, 65),
    (1, 271),
    (223, 65),
    (1, 271),
    (843, 65),
    (1, 26),
    (68, 65),
];

const NORMAL_EAST: &[(usize, u32)] = &[
    (256, 18),
    (2384, 65),
    (1, 271),
    (31, 65),
    (1, 271),
    (239, 65),
    (1, 271),
    (15, 65),
    (1, 271),
    (248, 65),
    (1, 26),
    (680, 65),
    (1, 26),
    (16, 65),
    (1, 26),
    (220, 65),
];

const CHARGED_WEST: &[(usize, u32)] = &[
    (256, 18),
    (1173, 65),
    (1, 26),
    (1001, 65),
    (1, 272),
    (254, 65),
    (2, 272),
    (14, 65),
    (1, 272),
    (68, 65),
    (1, 26),
    (139, 65),
    (1, 272),
    (14, 65),
    (2, 272),
    (13, 65),
    (3, 272),
    (14, 65),
    (2, 272),
    (137, 65),
    (1, 26),
    (84, 65),
    (2, 272),
    (15, 65),
    (1, 272),
    (255, 65),
    (1, 272),
    (640, 65),
];

const CHARGED_EAST: &[(usize, u32)] = &[
    (256, 18),
    (1804, 65),
    (1, 26),
    (627, 65),
    (1, 272),
    (4, 65),
    (1, 26),
    (218, 65),
    (1, 272),
    (15, 65),
    (2, 272),
    (14, 65),
    (1, 272),
    (223, 65),
    (1, 272),
    (15, 65),
    (1, 272),
    (674, 65),
    (1, 26),
    (236, 65),
];
