//! 单次操作用的只读视图：玩家、掉落与容器。
//!
//! `mw_actions::base::BaseViews` 要求视图类型是 `'static`，不能借用宿主状态，
//! 所以这里都是只含本次操作所需数据的小副本，构造成本与世界大小无关。

use super::players::Players;
use super::PlayerPose;
use mw_items::{ItemRegistry, RecipeRegistry};
use mw_mod_drops::{DropStack, DropView, DropsRead};
use mw_mod_player::{PlayerCore, PlayerRead, PlayerStage, Pose};
use mw_runtime::action::ResKey;
use mw_session::PlayerId;
use mw_world::NameTable;
use std::sync::Arc;

/// 发令玩家的状态副本。位姿可由服务端验证过的位置覆盖。
pub(super) struct PlayerSnap {
    reg: Arc<ItemRegistry>,
    recipes: Arc<RecipeRegistry>,
    id: u64,
    core: Option<PlayerCore>,
    rev: u64,
    crouching: bool,
}

impl PlayerRead for PlayerSnap {
    fn registry(&self) -> &ItemRegistry {
        &self.reg
    }

    fn core(&self, player: u64) -> Option<&PlayerCore> {
        self.core.as_ref().filter(|_| player == self.id)
    }

    fn rev(&self, player: u64) -> u64 {
        if player == self.id {
            self.rev
        } else {
            0
        }
    }

    fn crouching(&self, player: u64) -> bool {
        player == self.id && self.crouching
    }

    fn recipes(&self) -> &RecipeRegistry {
        &self.recipes
    }
}

impl Players {
    /// 取玩家副本。`feet` 是在线位置验证给出的脚底位置，给出时以它为权威位姿。
    pub(super) fn snap(&self, player: PlayerId, feet: Option<[f32; 3]>) -> PlayerSnap {
        self.snap_inner(player, feet, false)
    }

    /// 取玩家副本，并带入在线位置验证给出的完整位姿（含潜行状态）。
    pub(super) fn snap_pose(&self, player: PlayerId, pose: Option<PlayerPose>) -> PlayerSnap {
        let feet = pose.map(|p| p.feet);
        let crouching = pose.is_some_and(|p| p.crouching);
        self.snap_inner(player, feet, crouching)
    }

    fn snap_inner(&self, player: PlayerId, feet: Option<[f32; 3]>, crouching: bool) -> PlayerSnap {
        let mut core = self.state.core(player.0).cloned();
        if let (Some(core), Some(feet)) = (core.as_mut(), feet) {
            core.pose = Pose {
                pos: feet.map(f64::from),
                ..core.pose
            };
        }
        PlayerSnap {
            reg: self.reg.clone(),
            recipes: self.recipes.clone(),
            id: player.0,
            rev: self.state.rev(player.0),
            core,
            crouching,
        }
    }

    /// 提交已核对的玩家差量。对已核对的修订不可失败。
    pub(super) fn commit_stage(&mut self, stage: PlayerStage, now_ms: u64) {
        mw_mod_player::commit(&mut self.state, stage, now_ms);
    }
}

/// 掉落域视图：只含被请求的那一堆与域修订。
pub(super) struct DropsSnap {
    pile: Option<DropStack>,
    rev: u64,
}

/// 把快照里的掉落转成物品键视图。物品表里没有该名称的掉落无法入包，视为不存在。
pub(super) fn stack_of(
    view: &DropView,
    names: &NameTable,
    items: &ItemRegistry,
) -> Option<DropStack> {
    // 服务端未接入原存档的数据号表，不能把有数据的物品降为普通物品。
    if view.data != 0 {
        return None;
    }
    let name = names.names().get(view.item as usize)?;
    let bare = name.strip_prefix("base:").unwrap_or(name);
    let key = [name.as_str(), bare]
        .into_iter()
        .find(|k| items.id(k).is_some())?;
    Some(DropStack {
        id: view.id,
        pos: view.pos,
        key: ResKey::plain(key.to_owned()),
        count: view.count,
        delay_ms: (view.delay * 1000.0 - 1e-2).max(0.0).ceil() as u32,
    })
}

impl DropsSnap {
    pub(super) fn new(pile: Option<DropStack>, rev: u64) -> Self {
        Self { pile, rev }
    }
}

impl DropsRead for DropsSnap {
    fn get(&self, id: u64) -> Option<DropStack> {
        self.pile.clone().filter(|p| p.id == id)
    }

    fn near(&self, _pos: [f32; 3], _r: f32) -> Vec<DropStack> {
        Vec::new()
    }

    fn rev(&self) -> u64 {
        self.rev
    }

    /// 本视图不用于生成，容量为 0，误用会被域拒绝。
    fn room(&self) -> u32 {
        0
    }

    fn max_stack(&self, _item: &str) -> Option<u32> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn registry() -> Arc<ItemRegistry> {
        Arc::new(mw_sandbox::builtin().unwrap().0)
    }

    #[test]
    fn snap_exposes_only_the_acting_player_and_takes_the_verified_position() {
        let mut players = Players::new(registry(), Default::default());
        players.admit(PlayerId(1), None, [0.5, 80.0, 0.5], 0);
        players.admit(PlayerId(2), None, [9.5, 80.0, 9.5], 0);
        let snap = players.snap(PlayerId(1), Some([3.0, 4.0, 5.0]));
        assert_eq!(snap.core(1).unwrap().pose.pos, [3.0, 4.0, 5.0]);
        assert!(snap.core(2).is_none());
        assert_eq!(snap.rev(2), 0);
        let own = players.snap(PlayerId(2), None);
        assert_eq!(own.core(2).unwrap().pose.pos, [9.5, 80.0, 9.5]);
        assert!(players.snap(PlayerId(3), None).core(3).is_none());
    }

    #[test]
    fn snap_pose_propagates_crouching_only_for_the_acting_player() {
        let mut players = Players::new(registry(), Default::default());
        players.admit(PlayerId(1), None, [0.5, 80.0, 0.5], 0);
        let pose = PlayerPose {
            feet: [0.5, 5.6, 0.5],
            crouching: true,
            ..PlayerPose::default()
        };
        let crouched = players.snap_pose(PlayerId(1), Some(pose));
        assert_eq!(
            crouched.core(1).unwrap().pose.pos,
            [0.5, f64::from(5.6_f32), 0.5]
        );
        assert!(crouched.crouching(1));
        assert!(!crouched.crouching(2));
        let standing = players.snap_pose(
            PlayerId(1),
            Some(PlayerPose {
                crouching: false,
                ..pose
            }),
        );
        assert!(!standing.crouching(1));
        assert!(!players.snap_pose(PlayerId(1), None).crouching(1));
        assert!(!players.snap(PlayerId(1), Some(pose.feet)).crouching(1));
    }

    #[test]
    fn piles_map_by_name_and_unknown_items_cannot_be_picked() {
        let items = registry();
        let names = NameTable::from_names(vec!["base:sand".into(), "base:no_such".into()]);
        let view = |item| DropView {
            id: 4,
            pos: [1.0, 2.0, 3.0],
            vel: [0.0; 3],
            item,
            data: 0,
            count: 3,
            age: 0.0,
            delay: 0.0004,
        };
        assert!(stack_of(&DropView { data: 1, ..view(0) }, &names, &items).is_none());
        let pile = stack_of(&view(0), &names, &items).unwrap();
        assert_eq!(pile.key, ResKey::plain("sand"));
        assert_eq!((pile.count, pile.delay_ms), (3, 1));
        assert!(stack_of(&view(1), &names, &items).is_none());
        assert!(stack_of(&view(9), &names, &items).is_none());
        let snap = DropsSnap::new(Some(pile), 7);
        assert!(snap.get(4).is_some() && snap.get(5).is_none());
        assert_eq!((snap.rev(), snap.room()), (7, 0));
    }
}
