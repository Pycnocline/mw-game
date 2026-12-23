//! 挖掘、破坏与放置方块音效：覆盖主世界与附着空间（载具、大环）。

use super::surface_at;
use mw_audio::{surface_of, Cue, Sound, Surface};
use mw_play::{FrameOutput, SpaceBlockAction, SpaceBlockCue, VoxelGame};
use mw_player::MiningEvent;
use mw_world::{BlockId, BlockPos, BlockRegistry};

/// 挖掘中每隔多久响一下，秒。
const DIG_EVERY: f32 = 0.28;

/// 跨帧记录挖掘节拍与最近一次挖掘的材质。
pub(super) struct MiningSound {
    timer: f32,
    surface: Surface,
}

impl Default for MiningSound {
    fn default() -> Self {
        Self {
            timer: 0.0,
            surface: Surface::Stone,
        }
    }
}

/// 按方块编号解析材质音效类别。
pub(super) fn surface_of_block(game: &VoxelGame, block: BlockId) -> Surface {
    game.registry()
        .def(block)
        .map_or(Surface::Stone, |d| surface_of(&d.name))
}

fn cell_center(x: i32, y: i32, z: i32) -> [f32; 3] {
    [x as f32 + 0.5, y as f32 + 0.5, z as f32 + 0.5]
}

impl MiningSound {
    /// 推进一帧并按需要发出挖掘、破坏与放置音效提示。
    pub(super) fn update(
        &mut self,
        game: &VoxelGame,
        out: &FrameOutput,
        dt: f32,
        emit: &mut impl FnMut(Cue),
    ) {
        self.timer = (self.timer - dt).max(0.0);
        match out.mining {
            MiningEvent::Progress { cell, .. } => {
                let p = BlockPos::new(cell.x, cell.y, cell.z);
                self.surface = surface_at(game, p);
                if self.timer == 0.0 {
                    self.timer = DIG_EVERY;
                    emit(
                        Cue::new(Sound::Dig(self.surface)).at(cell_center(cell.x, cell.y, cell.z)),
                    );
                }
            }
            MiningEvent::Break(cell) => {
                emit(Cue::new(Sound::Break(self.surface)).at(cell_center(cell.x, cell.y, cell.z)));
            }
            MiningEvent::Idle => {
                if let Some(cue) = out.space_mining {
                    self.emit_space_cue(game, cue, emit);
                }
            }
        }
        if let Some(p) = out.placed {
            emit(Cue::new(Sound::Place(surface_at(game, p))).at(cell_center(p.x, p.y, p.z)));
        }
    }

    fn emit_space_cue(&mut self, game: &VoxelGame, cue: SpaceBlockCue, emit: &mut impl FnMut(Cue)) {
        let surface = surface_of_block(game, cue.block);
        match cue.action {
            SpaceBlockAction::Dig => {
                self.surface = surface;
                if self.timer == 0.0 {
                    self.timer = DIG_EVERY;
                    emit(Cue::new(Sound::Dig(surface)).at(cue.at));
                }
            }
            SpaceBlockAction::Break => {
                self.surface = surface;
                emit(Cue::new(Sound::Break(surface)).at(cue.at));
            }
            SpaceBlockAction::Place => {
                emit(Cue::new(Sound::Place(surface)).at(cue.at));
            }
        }
    }
}
