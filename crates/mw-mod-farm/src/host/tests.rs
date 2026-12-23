//! 宿主规则的单元测试：分类、拆除掉落，以及开垦到收获的一轮与分步推进无关。

use super::*;
use mw_runtime::local::Interval;
use mw_world::environment::{Environment, WeatherRegistry, DEFAULT_DAY_MS};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos, WorldEvent};

const WATER: BlockId = BlockId(2);
const POS: BlockPos = BlockPos::new(2, 0, 0);

struct Flat(Chunk);

impl Grid for Flat {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        (pos == ChunkPos::new(0, 0, 0)).then_some(&self.0)
    }
    fn is_water(&self, block: BlockId) -> bool {
        block == WATER
    }
}

fn flat() -> Flat {
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(3, 0, 1), WATER);
    Flat(chunk)
}

fn run(frames: &[u64]) -> FarmHost {
    let weather = WeatherRegistry::new();
    let mut env = Environment::new(DEFAULT_DAY_MS).unwrap();
    env.advance_to(60_000, 7, &weather);
    let view = env.view(&weather);
    let env = Env {
        seed: 7,
        weather: &weather,
        view: &view,
    };
    let grid = flat();
    let mut host = FarmHost::new();
    host.till(POS, 0);
    host.plant_cell(POS, 0);
    host.refresh(&grid, env, POS, 0);
    let mut from = 0;
    for &to in frames {
        let events = [WorldEvent::ChunkLoaded(ChunkPos::new(0, 0, 0))];
        host.step(&grid, env, &events, Interval { from, to });
        from = to;
    }
    host
}

#[test]
fn classifies_by_block_and_held_item() {
    assert_eq!(use_kind("base:dirt", Some(WOODEN_HOE)), Some(UseKind::Till));
    assert_eq!(
        use_kind("base:grass", Some(WOODEN_HOE)),
        Some(UseKind::Till)
    );
    assert_eq!(use_kind("base:dirt", Some(SEED_WHEAT)), None);
    assert_eq!(
        use_kind(FARMLAND_BLOCK, Some(SEED_WHEAT)),
        Some(UseKind::Plant(&FIELD_CROPS[0]))
    );
    assert_eq!(use_kind(FARMLAND_BLOCK, Some(WOODEN_HOE)), None);
    assert_eq!(use_kind("base:crop_wheat_s3", None), Some(UseKind::Harvest));
}

#[test]
fn update_frequency_does_not_change_the_saved_bytes() {
    // 正常游戏每阶段有 75%..=125% 随机抖动，WILD_TRAITS 4 阶段理论最大约 9091 * 4 * 1.25 = 45_456 ms，取 50_000 ms 确保成熟。
    let once = run(&[50_000]);
    let sliced = run(&[50, 1_000, 1_001, 9_999, 20_000, 33_333, 50_000]);
    assert_eq!(once.save(), sliced.save());
    let cell = once.cell(POS).unwrap();
    assert_eq!(cell.state, Some(PlotState::Mature));
}

#[test]
fn harvest_and_break_follow_the_single_player_numbers() {
    let mut host = run(&[50_000]);
    assert!(host.harvest(POS, 50_000).is_some_and(|n| n >= 1));
    assert!(
        host.cell(POS).is_some_and(|c| c.state.is_some()),
        "收获后作物重新开始生长"
    );
    let mut ripe = run(&[50_000]);
    let drops = ripe.break_crop(POS.offset([0, 1, 0]), 4, 50_000);
    assert_eq!(
        drops,
        CropDrops {
            produce: 2,
            seeds: 2
        }
    );
    assert!(ripe.cell(POS).is_some_and(|c| c.state.is_none()));
    let mut young = run(&[1_000]);
    let drops = young.break_crop(POS.offset([0, 1, 0]), 1, 1_000);
    assert_eq!(
        drops,
        CropDrops {
            produce: 0,
            seeds: 1
        }
    );
    assert_eq!(young.break_farmland(POS, 1_000), Some(false));
    assert_eq!(young.break_farmland(POS, 1_000), None);
}

#[test]
fn compost_restores_the_nutrient_a_crop_has_used() {
    assert_eq!(
        use_kind("base:crop_wheat_s2", Some(COMPOST)),
        Some(UseKind::Feed)
    );
    assert_eq!(use_kind("base:dirt", Some(COMPOST)), None);
    let mut host = run(&[60_000]);
    let before = host.cell(POS).unwrap().nutrient;
    assert!(before < 100, "长过几个阶段后养分应减少：{before}");
    assert!(host.feed(POS, 60_000));
    assert_eq!(host.cell(POS).unwrap().nutrient, (before + 25).min(100));
    assert!(!host.feed(BlockPos::new(9, 0, 9), 60_000), "空地不耗堆肥");
}
