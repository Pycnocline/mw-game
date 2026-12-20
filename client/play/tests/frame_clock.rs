//! 本机帧钩子、生物、环境和生产必须共用运行时结转的同一段毫秒区间。

use mw_items::{ItemStack, PlayerInv};
use mw_play::{
    default_items, GameplayPack, Mode, PackConfig, PackContext, Survival, VoxelGame, EAT_MS,
};
use mw_player::FrameInput;
use mw_runtime::{local::Interval, Stage};
use mw_stream::StreamConfig;
use mw_world::{World, WorldEvent};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

#[derive(Default)]
struct Trace {
    ctx: Vec<(u64, u64, u64, u64)>,
    stages: Vec<(u64, u64)>,
}

struct Probe(Arc<Mutex<Trace>>);

impl GameplayPack for Probe {
    fn id(&self) -> &'static str {
        "base:clock_probe"
    }

    fn step_ctx(&mut self, ctx: &mut PackContext<'_>, _: &[WorldEvent], t: Interval) -> bool {
        self.0
            .lock()
            .unwrap()
            .ctx
            .push((t.from, t.to, ctx.now_ms, ctx.actors.sim_ms()));
        false
    }

    fn step(&mut self, _: Stage, _: &mut World, _: &[WorldEvent], t: Interval) -> bool {
        self.0.lock().unwrap().stages.push((t.from, t.to));
        false
    }
}

fn open(dir: Option<PathBuf>) -> (VoxelGame, Arc<Mutex<Trace>>) {
    let trace = Arc::new(Mutex::new(Trace::default()));
    let config = StreamConfig {
        radius_h: 1,
        radius_v: 1,
        threads: 1,
        ..Default::default()
    };
    let mut packs = PackConfig::default();
    packs.packs.push(Box::new(Probe(trace.clone())));
    let game = VoxelGame::open_with_packs(
        &Default::default(),
        dir,
        42,
        config,
        Default::default(),
        packs,
    )
    .unwrap();
    (game, trace)
}

#[test]
fn fractional_frames_match_one_exact_frame_at_every_boundary() {
    let (mut split, trace) = open(None);
    let (mut single, _) = open(None);
    let input = FrameInput::default();
    // 1 / 512 秒恰好是 1,953,125 纳秒。64 帧合计 125 毫秒。
    for i in 1..=64_u64 {
        let frame = split.frame(&input, 1.0 / 512.0);
        let (from, to) = ((i - 1) * 125 / 64, i * 125 / 64);
        assert_eq!(frame.environment.sim_ms, to);
        assert_eq!(split.base_snapshot().now_ms, to);
        assert_eq!(split.actor_sim_ms(), to);
        let calls = trace.lock().unwrap();
        assert_eq!(calls.ctx.last(), Some(&(from, to, to, to)));
        assert_eq!(calls.stages.last(), Some(&(from, to)));
    }
    single.frame(&input, 0.125);
    assert_eq!(split.actor_sim_ms(), single.actor_sim_ms());
    assert_eq!(split.base_snapshot(), single.base_snapshot());
    #[cfg(feature = "factory")]
    assert_eq!(split.production_snapshot(), single.production_snapshot());
}

#[test]
fn sub_microsecond_rounding_and_invalid_frames_do_not_move_actors_early() {
    let (mut game, trace) = open(None);
    for dt in [0.0004996, 0.0, -1.0, f32::NAN, f32::INFINITY, 0.0004996] {
        game.frame(&FrameInput::default(), dt);
        assert_eq!(game.actor_sim_ms(), 0);
        assert_eq!(game.base_snapshot().now_ms, 0);
    }
    game.frame(&FrameInput::default(), 0.000001);
    let calls = trace.lock().unwrap();
    assert_eq!(
        calls.ctx,
        [(0, 0, 0, 0); 6]
            .into_iter()
            .chain([(0, 1, 1, 1)])
            .collect::<Vec<_>>()
    );
    assert_eq!(calls.stages.len(), 7);
    assert_eq!(game.actor_sim_ms(), 1);
}

#[test]
fn an_actor_cursor_ahead_of_the_world_does_not_shift_the_pack_clock() {
    let (mut game, trace) = open(None);
    game.step_actors_ms(3);
    for actor_ms in [3, 3, 3, 4] {
        game.frame(&FrameInput::default(), 0.001);
        assert_eq!(game.actor_sim_ms(), actor_ms);
    }
    let calls = trace.lock().unwrap();
    assert_eq!(
        calls.ctx,
        [(0, 1, 1, 3), (1, 2, 2, 3), (2, 3, 3, 3), (3, 4, 4, 4)]
    );
}

#[test]
fn reloaded_half_millisecond_reaches_both_player_timers_and_pack_hooks() {
    let dir = std::env::temp_dir().join(format!("mw-play-frame-clock-{}", std::process::id()));
    std::fs::create_dir(&dir).unwrap();
    {
        let (mut game, _) = open(Some(dir.clone()));
        game.frame(&FrameInput::default(), 0.0005);
        assert_eq!(game.actor_sim_ms(), 0);
        game.save().unwrap();
    }
    let (mut game, trace) = open(Some(dir.clone()));
    game.restore_hunger("standard 5");
    game.restore_vitals("10 50");
    let (items, _) = default_items().unwrap();
    let mut inv = PlayerInv::new();
    inv.inv
        .set(0, Some(ItemStack::new(items.id("berry").unwrap(), 2)));
    let mut s = Survival {
        inv: &mut inv,
        items: &items,
        mode: Mode::Survival,
    };
    let hold = FrameInput {
        use_held: true,
        ..Default::default()
    };
    game.frame_with(&hold, 0.0, &mut s);
    assert_eq!(game.vitals_view().air_ms, 50);
    assert_eq!(game.hunger_view().eating, 0.0);
    game.frame_with(&hold, 0.0005, &mut s);
    assert_eq!(game.hunger_view().eating, 1.0 / EAT_MS as f32);
    assert_eq!(trace.lock().unwrap().ctx, [(0, 0, 0, 0), (0, 1, 1, 1)]);
    // 体征域按固定 50 ms 一步推进，不足一步的毫秒留作余数：重载后的半毫秒让这一帧推进 1 ms，
    // 余数再累计 48 ms 仍不到一步，第 50 ms 才走出第一步（不淹水时氧气回升）。
    assert_eq!(game.vitals_view().air_ms, 50);
    for _ in 0..48 {
        game.frame_with(&hold, 0.001, &mut s);
    }
    assert_eq!(game.vitals_view().air_ms, 50, "累计 49 ms，还差一毫秒");
    game.frame_with(&hold, 0.001, &mut s);
    assert!(game.vitals_view().air_ms > 50, "累计 50 ms，走出第一步");
    drop(game);
    std::fs::remove_dir_all(dir).unwrap();
}
