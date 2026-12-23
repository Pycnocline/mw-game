//! 只有最高档才有的附加通道一起装卸：远景、全局光照和爆炸。

use crate::{blast_view, far_view, global_light};
use mw_graphics::Renderer;
use mw_play::VoxelGame;

/// 换世界或重建渲染器时撤掉旧的。
pub fn reset(gpu: &mut Renderer) {
    far_view::reset(gpu);
    global_light::reset(gpu);
    blast_view::reset(gpu);
}

/// 每帧按当前档位和设置装上或撤掉。
pub fn sync(gpu: &mut Renderer, game: &VoxelGame) {
    far_view::sync(gpu, game);
    global_light::sync(gpu);
    blast_view::sync(gpu);
}

/// 离屏截图和测速用：装好，并等远景算出来。
pub fn ready(gpu: &mut Renderer, game: &VoxelGame) {
    far_view::ready(gpu, game);
    global_light::sync(gpu);
    blast_view::sync(gpu);
}
