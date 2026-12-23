//! 挖掘、破坏与放置方块音效：消费统一表现事件 `FxEvent`，覆盖主世界与附着空间。

use mw_audio::{surface_of, Cue, Sound, Surface};
use mw_play::{FxEvent, VoxelGame};
use mw_world::{BlockId, BlockRegistry};

/// 挖掘中每隔多久响一下，秒。
const DIG_EVERY: f32 = 0.28;

/// 跨帧记录挖掘节拍。
#[derive(Default)]
pub(super) struct MiningSound {
    timer: f32,
}

/// 按方块编号解析材质音效类别。
#[allow(dead_code)]
pub(super) fn surface_of_block(game: &VoxelGame, block: BlockId) -> Surface {
    game.registry()
        .def(block)
        .map_or(Surface::Stone, |d| surface_of(&d.name))
}

impl MiningSound {
    /// 推进一帧并按统一表现事件发出挖掘、破坏与放置音效提示。
    pub(super) fn update(&mut self, events: &[FxEvent], dt: f32, emit: &mut impl FnMut(Cue)) {
        self.timer = (self.timer - dt).max(0.0);
        for ev in events {
            match ev {
                FxEvent::DigProgress { at, name, .. } => {
                    if self.timer == 0.0 {
                        self.timer = DIG_EVERY;
                        emit(Cue::new(Sound::Dig(surface_of(name))).at(*at));
                    }
                }
                FxEvent::BlockBreak { at, name, .. } => {
                    emit(Cue::new(Sound::Break(surface_of(name))).at(*at));
                }
                FxEvent::BlockPlace { at, name, .. } => {
                    emit(Cue::new(Sound::Place(surface_of(name))).at(*at));
                }
                _ => {}
            }
        }
    }
}
