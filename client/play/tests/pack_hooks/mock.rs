//! Shared mock `GameplayPack` harness for `pack_hooks` integration tests.

use mw_items::{Catalog, DataError, ItemRegistry};
use mw_play::{
    ActorTypeReg, GameplayPack, InteractionOutcome, LookLine, PackConfig, PackContext, VoxelGame,
};
use mw_player::FrameInput;
use mw_runtime::local::Interval;
use mw_runtime::{ActorPose, ActorSpec, Residency};
use mw_stream::StreamConfig;
use mw_world::{BlockDef, BlockId, BlockPos, Registry, World, WorldEvent};
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

pub const MOCK_KIND: &str = "base:mock_critter";
pub const MOCK_BLOCK: &str = "base:mock_totem";
pub const MOCK_ITEM: &str = "mock_wand";
pub const MOCK_ITEM_JSON: &str = r#"{"items":[{"key":"mock_wand","name":"Mock Wand","category":"tool","max_stack":1,"color":8388736}]}"#;
static SEQ: AtomicU64 = AtomicU64::new(0);

pub fn cfg() -> StreamConfig {
    StreamConfig {
        radius_h: 2,
        radius_v: 1,
        threads: 2,
        ..StreamConfig::default()
    }
}

pub fn temp_dir(tag: &str) -> PathBuf {
    let n = SEQ.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("mw-play-hooks-{tag}-{}-{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    d
}

pub fn settle(game: &mut VoxelGame) {
    for _ in 0..200 {
        game.frame(&FrameInput::default(), 0.016);
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
}

#[derive(Default)]
pub struct Log {
    pub attacks: Vec<u64>,
    pub actor_uses: Vec<u64>,
    pub block_uses: Vec<BlockPos>,
    pub block_breaks: Vec<BlockPos>,
    pub steps: usize,
    pub saw_moved_delta: bool,
    pub move_across_chunk: Option<u64>,
}

pub struct MockPack {
    pub log: Arc<Mutex<Log>>,
}

impl GameplayPack for MockPack {
    fn id(&self) -> &'static str {
        "base:mock_hooks"
    }

    fn register_blocks(&self, registry: &mut Registry) -> Result<(), String> {
        let mut def = BlockDef::solid(MOCK_BLOCK, 0);
        def.break_ms = 0;
        registry.register(def)?;
        Ok(())
    }

    fn register_items(&self, catalog: &mut Catalog) -> Result<(), DataError> {
        catalog.append(MOCK_ITEM_JSON, r#"{"recipes":[]}"#)
    }

    fn register_actors(&self) -> Vec<ActorTypeReg> {
        vec![ActorTypeReg {
            kind: MOCK_KIND,
            spec: ActorSpec {
                half_width_mm: 400,
                height_mm: 1_500,
                speed_mm_s: 0,
                residency: Residency::Persistent,
            },
            tile_block: "base:stone",
        }]
    }

    fn step_ctx(&mut self, ctx: &mut PackContext<'_>, _: &[WorldEvent], _: Interval) -> bool {
        let mut log = self.log.lock().unwrap();
        log.steps += 1;
        if let Some(id) = log.move_across_chunk.take() {
            if let Some(rec) = ctx.actors.record(id) {
                let target = ActorPose {
                    pos_mm: [
                        rec.pose.pos_mm[0] + 16_000,
                        rec.pose.pos_mm[1],
                        rec.pose.pos_mm[2],
                    ],
                    vel_mm_s: [0; 3],
                    yaw_mdeg: 90_000,
                };
                if ctx.actors.set_pose(id, target).is_some() {
                    log.saw_moved_delta = ctx
                        .actors
                        .in_chunk(target.chunk())
                        .iter()
                        .any(|r| r.id == id);
                }
            }
        }
        false
    }

    fn on_use_block(
        &mut self,
        pos: BlockPos,
        _: glam::IVec3,
        _: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        self.log.lock().unwrap().block_uses.push(pos);
        InteractionOutcome::Consumed
    }

    fn on_break_block(
        &mut self,
        pos: BlockPos,
        _: BlockId,
        ctx: &mut PackContext<'_>,
    ) -> InteractionOutcome {
        self.log.lock().unwrap().block_breaks.push(pos);
        let _ = ctx.drop_by_key(pos, MOCK_ITEM, 1);
        InteractionOutcome::Consumed
    }

    fn on_attack_actor(&mut self, id: u64, _: &mut PackContext<'_>) -> InteractionOutcome {
        self.log.lock().unwrap().attacks.push(id);
        InteractionOutcome::Consumed
    }

    fn on_use_actor(&mut self, id: u64, _: &mut PackContext<'_>) -> InteractionOutcome {
        self.log.lock().unwrap().actor_uses.push(id);
        InteractionOutcome::Consumed
    }

    fn look_block(
        &self,
        _: BlockPos,
        block_id: &str,
        _: &World,
        _: &Registry,
        _: &ItemRegistry,
    ) -> Vec<LookLine> {
        if block_id == MOCK_BLOCK {
            vec![LookLine::brief("Mock totem ready")]
        } else {
            Vec::new()
        }
    }

    fn look_actor(&self, _: u64, kind: &str, _: &World, _: &ItemRegistry) -> Vec<LookLine> {
        if kind == MOCK_KIND {
            vec![LookLine::brief("Friendly mock critter")]
        } else {
            Vec::new()
        }
    }
}

pub fn open_mock(dir: Option<PathBuf>, seed: i64, log: Arc<Mutex<Log>>) -> VoxelGame {
    VoxelGame::open_with_packs(
        &Default::default(),
        dir,
        seed,
        cfg(),
        Default::default(),
        PackConfig::with_packs(vec![Box::new(MockPack { log })]),
    )
    .unwrap()
}
