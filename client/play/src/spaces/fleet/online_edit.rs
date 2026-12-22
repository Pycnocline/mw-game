//! 联机时站在载具上挖放：本机先画出来，同时发命令，成不成以服务端为准。
use crate::game::VoxelGame;
use crate::game_edit::face_of;
use crate::remote::RemoteCmd;
use crate::survival::Hand;
use mw_actions::BREAK_NO_DROP;
use mw_fleet::DeckEdit;
use mw_player::{FrameInput, FrameOutput, MiningEvent, UseAction};
use mw_space_store::{Space, SpaceKey};
use mw_world::{can_harvest, can_stand, BlockId, BlockPos, BlockRegistry, AIR};

impl VoxelGame {
    /// 与单机的 `edit_space` 对应。
    pub(in crate::spaces) fn edit_deck(
        &mut self,
        key: SpaceKey,
        out: &FrameOutput,
        input: &FrameInput,
        (block, hand): (Option<BlockId>, Hand),
        notices: &mut Vec<String>,
    ) {
        let craft = self.dim.spaces.yard.as_ref();
        let craft = craft.is_some_and(|y| y.fleet.pose(key).is_some());
        if let MiningEvent::Break(c) = out.mining {
            if craft {
                self.dig_deck(key, BlockPos::new(c.x, c.y, c.z), input);
            } else {
                notices.push(crate::i18n::tr("play.vehicle.no_edit_online"));
            }
        } else if let (Some(UseAction::Place(c)), Some(block)) = (out.action, block) {
            let at = BlockPos::new(c.x, c.y, c.z);
            if !craft {
                notices.push(crate::i18n::tr("play.vehicle.no_edit_online"));
            } else if !self.fill_deck(key, at, out, (block, hand)) {
                notices.push(crate::i18n::tr("play.space.not_yet"));
            }
        }
    }

    fn dig_deck(&mut self, key: SpaceKey, at: BlockPos, input: &FrameInput) {
        let old = self.dim.spaces.spaces.get(key).map_or(AIR, |s| s.get(at));
        if old == AIR || !self.guess(key, at, AIR) {
            return;
        }
        let gives = can_harvest(self.registry.harvest(old), input.held_tool);
        self.push_remote_use(RemoteCmd::Deck(DeckEdit {
            space: key.0,
            pos: [at.x, at.y, at.z],
            face: if gives { 0 } else { BREAK_NO_DROP },
            put: None,
        }));
    }

    /// 返回假表示这种方块不能放在车上。
    fn fill_deck(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        out: &FrameOutput,
        (block, hand): (BlockId, Hand),
    ) -> bool {
        let Some(hit) = out.target else {
            return true;
        };
        let ctx = self.placement_ctx(hit, &out.camera);
        let block = self.registry.placement(block, &ctx);
        let yard = self.dim.spaces.yard.as_ref();
        // 箱子、熔炉这些联机时还不能放到车上。
        let shut = |b| self.registry.def(b).is_some_and(|d| !d.usable);
        if !yard.is_some_and(|y| y.takes(&*self.registry, block)) || !shut(block) {
            return false;
        }
        let Some(face) = face_of(hit.normal) else {
            return true;
        };
        let stands = |s: &Space| can_stand(s, &*self.registry, at, block);
        if !self.dim.spaces.spaces.get(key).is_some_and(stands) || !self.guess(key, at, block) {
            return true;
        }
        self.push_remote_use(RemoteCmd::Deck(DeckEdit {
            space: key.0,
            pos: hit.cell.to_array(),
            face,
            put: Some((u8::from(hand == Hand::Off), ctx.to_code())),
        }));
        true
    }

    fn guess(&mut self, key: SpaceKey, at: BlockPos, block: BlockId) -> bool {
        let host = &mut self.dim.spaces;
        let yard = host.yard.as_mut();
        yard.is_some_and(|y| {
            let playback = &mut y.online.playback;
            playback.guess(&mut host.spaces, key, at, block)
        })
    }
}
