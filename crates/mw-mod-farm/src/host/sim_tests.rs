//! 模拟距离冻结与恢复：范围外耕地作物与树苗保留进度，重新进入后继续推进。

use super::*;
use mw_runtime::local::Interval;
use mw_world::environment::{Environment, TimeOfDay, WeatherRegistry, DEFAULT_DAY_MS};
use mw_world::{BlockId, BlockPos, Chunk, ChunkPos, LocalPos};

const WATER: BlockId = BlockId(2);

struct WetGrid(Chunk);

impl Grid for WetGrid {
    fn chunk(&self, pos: ChunkPos) -> Option<&Chunk> {
        (pos == ChunkPos::new(0, 0, 0)).then_some(&self.0)
    }

    fn is_water(&self, block: BlockId) -> bool {
        block == WATER
    }
}

#[test]
fn frozen_crop_and_sapling_keep_progress_and_resume_after_reentry() {
    let farm_pos = BlockPos::new(0, 0, 0);
    let sapling_pos = BlockPos::new(2, 1, 0);
    let far_chunk = ChunkPos::new(0, 0, 0);
    let mut chunk = Chunk::default();
    chunk.set(LocalPos::new(1, 0, 0), WATER);
    let grid = WetGrid(chunk);
    let weather = WeatherRegistry::new();
    let mut env_state = Environment::new(DEFAULT_DAY_MS).unwrap();
    env_state.set_time_of_day(TimeOfDay::Day.phase_ms(DEFAULT_DAY_MS));
    let view = env_state.view(&weather);
    let env = Env {
        seed: 7,
        weather: &weather,
        view: &view,
    };

    let mut host = FarmHost::new();
    host.till(farm_pos, 0);
    host.plant_cell(farm_pos, 0);
    host.refresh(&grid, env, farm_pos, 0);
    host.plant_sapling_seeded(sapling_pos, 0, env.seed);
    let init_sapling = host.sapling(sapling_pos).unwrap();
    let initial_cell = host.cell(farm_pos).unwrap();
    let PlotState::Growing {
        due_ms: initial_due,
        ..
    } = initial_cell.state.unwrap()
    else {
        panic!("expected growing crop");
    };

    // 冻结推进 SAPLING_GROW_MS 毫秒（50 ms 步长 = 20 Hz 切分）。
    let freeze_ms = SAPLING_GROW_MS;
    for t in (0..freeze_ms).step_by(50) {
        let stepped = host.step_in(
            &grid,
            env,
            &[],
            Interval {
                from: t,
                to: t + 50,
            },
            &|_| false,
        );
        assert!(stepped.sync.is_empty());
        assert!(stepped.grow.is_empty());
    }
    let frozen_cell = host.cell(farm_pos).unwrap();
    assert_eq!(frozen_cell.stage, initial_cell.stage);
    match frozen_cell.state.unwrap() {
        PlotState::Growing { due_ms, .. } => {
            assert_eq!(due_ms, initial_due + freeze_ms, "剩余生长时间应严格不变");
        }
        other => panic!("冻结期间作物不应成熟或阻塞: {other:?}"),
    }
    let frozen_sapling = host.sapling(sapling_pos).unwrap();
    assert_eq!(frozen_sapling.stage, init_sapling.stage);
    assert_eq!(
        frozen_sapling.due_ms,
        init_sapling.due_ms + freeze_ms,
        "冻结期间树苗剩余阶段时间应严格不变"
    );

    // 恢复进入模拟范围：还需完成所有剩余活跃阶段时间才会成熟（冻结时间不计入）。
    let early = host.step_in(
        &grid,
        env,
        &[],
        Interval {
            from: freeze_ms,
            to: frozen_sapling.due_ms - 1,
        },
        &|c| c == far_chunk,
    );
    assert!(early.grow.is_empty(), "恢复后未满首阶段时长不应提前推进");
    let after_stage0 = host.sapling(sapling_pos).unwrap();
    assert_eq!(after_stage0.stage, 0);
    let _ = host.step_in(
        &grid,
        env,
        &[],
        Interval {
            from: frozen_sapling.due_ms - 1,
            to: frozen_sapling.due_ms,
        },
        &|c| c == far_chunk,
    );
    assert_eq!(host.sapling(sapling_pos).unwrap().stage, 1);
    let mature = host.step_in(
        &grid,
        env,
        &[],
        Interval {
            from: frozen_sapling.due_ms,
            to: freeze_ms + SAPLING_GROW_MS * 2,
        },
        &|c| c == far_chunk,
    );
    assert_eq!(mature.grow, vec![(sapling_pos, 0)]);
}
