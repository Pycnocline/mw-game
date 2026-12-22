//! 间接光实验的装卸。它要的体素网格由 [`crate::voxel_grid`] 送进渲染器。

use mw_graphics::Renderer;
use mw_lab_radiance::{Radiance, ID};
use std::cell::Cell;

thread_local! {
    static ON: Cell<bool> = const { Cell::new(false) };
}

/// 装上或撤掉间接光。已经装着就不动。
pub fn apply(on: bool, gpu: &mut Renderer) -> Result<(), String> {
    if on == ON.get() {
        return Ok(());
    }
    if on {
        gpu.set_scene_effect(ID, |device| Box::new(Radiance::new(device)))?;
    } else {
        gpu.remove_scene_effect(ID);
    }
    ON.set(on);
    Ok(())
}
