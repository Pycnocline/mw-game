//! 联机时站在载具或大环上挖放：本机先画出来，同时发命令，成不成以服务端为准。
use crate::game::VoxelGame;
use crate::game_edit::face_of;
use crate::remote::RemoteCmd;
use crate::survival::Hand;
use mw_actions::BREAK_NO_DROP;
use mw_fleet::DeckEdit;
use mw_player::{FrameInput, FrameOutput, MiningEvent, UseAction};
use mw_space_store::{Space, SpaceKey};
use mw_world::body::{cells_of, home_of};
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
        if let MiningEvent::Break(c) = out.mining {
            self.dig_deck(key, BlockPos::new(c.x, c.y, c.z), input);
        } else if let (Some(UseAction::Place(c)), Some(block)) = (out.action, block) {
            let at = BlockPos::new(c.x, c.y, c.z);
            if !self.fill_deck(key, at, out, (block, hand), notices) {
                notices.push(crate::i18n::tr("play.space.not_yet"));
            }
        }
    }

    fn dig_deck(&mut self, key: SpaceKey, at: BlockPos, input: &FrameInput) {
        let old = self.dim.spaces.spaces.get(key).map_or(AIR, |s| s.get(at));
        let world_at = self.dim.spaces.world_center(key, at);
        if old == AIR {
            return;
        }
        for cell in self.whole(key, at) {
            self.guess(key, cell, AIR);
        }
        if let Some(world_at) = world_at {
            self.dim.spaces.note_break(old, world_at);
        }
        let gives = can_harvest(self.registry.harvest(old), input.held_tool);
        self.push_remote_use(RemoteCmd::Deck(DeckEdit {
            space: key.0,
            pos: [at.x, at.y, at.z],
            face: if gives { 0 } else { BREAK_NO_DROP },
            put: None,
        }));
    }

    /// 拆 `at` 时一起没了的格子：整机的每一格，单格方块就是它自己。
    fn whole(&self, key: SpaceKey, at: BlockPos) -> Vec<BlockPos> {
        let Some(space) = self.dim.spaces.spaces.get(key) else {
            return Vec::new();
        };
        let reg = &*self.registry;
        let Some((home, block)) = home_of(space, reg, at) else {
            return vec![at];
        };
        let mine = |p: &BlockPos| home_of(space, reg, *p).is_some_and(|h| h.0 == home);
        let fills = cells_of(reg, home, block).filter(mine);
        fills.chain([home]).collect()
    }

    /// 返回假表示这种方块不能放在这上面。
    fn fill_deck(
        &mut self,
        key: SpaceKey,
        at: BlockPos,
        out: &FrameOutput,
        (block, hand): (BlockId, Hand),
        notices: &mut Vec<String>,
    ) -> bool {
        let Some(hit) = out.target else {
            return true;
        };
        let ctx = self.placement_ctx(hit, &out.camera);
        let block = self.registry.placement(block, &ctx);
        // 哪些机器能在环上转只有服务端知道，先画出来，不行再由它说。
        let ring = self.dim.spaces.rings.contains_key(&key);
        if !(ring || self.dim.spaces.accepts(&*self.registry, key, block)) {
            return false;
        }
        let Some(face) = face_of(hit.normal) else {
            return true;
        };
        let stands = |s: &Space| can_stand(s, &*self.registry, at, block);
        if !self.dim.spaces.spaces.get(key).is_some_and(stands) {
            return true;
        }
        let fills = if ring {
            self.body_room(key, at, block)
        } else {
            Some(Vec::new())
        };
        let Some(fills) = fills else {
            notices.push(crate::i18n::tr("play.space.no_room"));
            return true;
        };
        if !self.guess(key, at, block) {
            return true;
        }
        for (cell, fill) in fills {
            self.guess(key, cell, fill);
        }
        self.dim.spaces.note_place(key, at, block);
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
