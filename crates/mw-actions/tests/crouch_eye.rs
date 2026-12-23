//! 蹲姿与站姿下 `BaseViews::eye` 与向下极限触达距离的一致性校验。

use mw_actions::base::BaseViews;
use mw_actions::reach::{block_reach, check_reach};
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_containers::Containers;
use mw_mod_drops::{DropStack, DropsRead};
use mw_mod_player::{PlayerCore, PlayerRead, PlayersState, Pose};
use mw_mod_terrain::{BreakSpec, TerrainRead};
use mw_runtime::action::{OpenGate, Reject};
use mw_world::BlockId;
use std::sync::Arc;

const PLAYER: u64 = 1;

struct CrouchView {
    inner: PlayersState,
    crouching: bool,
}

impl PlayerRead for CrouchView {
    fn registry(&self) -> &ItemRegistry {
        self.inner.registry()
    }

    fn core(&self, player: u64) -> Option<&PlayerCore> {
        self.inner.core(player)
    }

    fn rev(&self, player: u64) -> u64 {
        self.inner.rev(player)
    }

    fn crouching(&self, player: u64) -> bool {
        player == PLAYER && self.crouching
    }

    fn recipes(&self) -> &RecipeRegistry {
        self.inner.recipes()
    }
}

struct EmptyTerrain;

impl TerrainRead for EmptyTerrain {
    fn block(&self, _: [i32; 3]) -> Option<BlockId> {
        None
    }

    fn chunk_rev(&self, _: [i32; 3]) -> Option<u64> {
        None
    }

    fn break_spec(&self, _: BlockId) -> Option<BreakSpec> {
        None
    }

    fn solid(&self, _: [i32; 3]) -> bool {
        false
    }

    fn block_id(&self, _: &str) -> Option<BlockId> {
        None
    }
}

struct EmptyDrops;

impl DropsRead for EmptyDrops {
    fn get(&self, _: u64) -> Option<DropStack> {
        None
    }

    fn near(&self, _: [f32; 3], _: f32) -> Vec<DropStack> {
        Vec::new()
    }

    fn rev(&self) -> u64 {
        0
    }

    fn room(&self) -> u32 {
        0
    }

    fn max_stack(&self, _: &str) -> Option<u32> {
        None
    }
}

fn players_at(items: Arc<ItemRegistry>, pos: [f64; 3]) -> PlayersState {
    let mut state = PlayersState::new(items);
    let pose = Pose {
        pos,
        yaw: 0.0,
        pitch: 0.0,
    };
    state.insert(PLAYER, PlayerCore::new(pose), 0);
    state
}

#[test]
fn base_views_eye_tracks_crouch_state_and_downward_reach() {
    let items = Arc::new(ItemRegistry::default());
    let pos = [0.5, 5.6, 0.5];
    let terrain = EmptyTerrain;
    let containers = Containers::new(items.clone());
    let drops = EmptyDrops;
    let gate = OpenGate;
    let target = [0, 1, 0];
    let reach = block_reach();

    let standing_player = CrouchView {
        inner: players_at(items.clone(), pos),
        crouching: false,
    };
    let standing = BaseViews {
        player: &standing_player,
        terrain: &terrain,
        containers: &containers,
        drops: &drops,
        gate: &gate,
    };
    let stand_eye = standing.eye(PLAYER).unwrap();
    assert!((stand_eye[1] - (5.6_f32 + 1.62)).abs() < 1e-5);
    // 站立眼高 7.22 到 [0, 1, 0] 顶面 y=2.0 为 5.22 > 5.0。
    assert_eq!(
        check_reach(stand_eye, target, reach),
        Err(Reject::OutOfReach)
    );

    let crouched_player = CrouchView {
        inner: players_at(items, pos),
        crouching: true,
    };
    let crouched = BaseViews {
        player: &crouched_player,
        terrain: &terrain,
        containers: &containers,
        drops: &drops,
        gate: &gate,
    };
    let crouch_eye = crouched.eye(PLAYER).unwrap();
    assert!((crouch_eye[1] - (5.6_f32 + 1.27)).abs() < 1e-5);
    // 下蹲眼高 6.87 到 [0, 1, 0] 顶面 y=2.0 为 4.87 <= 5.0。
    assert_eq!(check_reach(crouch_eye, target, reach), Ok(()));
    // 缺席玩家仍返回 None。
    assert!(crouched.eye(PLAYER + 1).is_none());
}
