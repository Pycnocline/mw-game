//! egui 纹理增量同步辅助：供正常帧与场景切换跳帧复用。

use super::Renderer;

impl Renderer {
    /// 同步 egui 纹理增量（先上传新增/更新，再释放过期纹理）。
    pub fn apply_egui_textures(&mut self, delta: egui::TexturesDelta) {
        self.set_egui_textures(&delta.set);
        self.free_egui_textures(delta.free);
    }

    pub(crate) fn set_egui_textures(
        &mut self,
        set: &[(egui::TextureId, egui::epaint::ImageDelta)],
    ) {
        let s = &self.screen;
        for (id, delta) in set {
            self.hud.update_texture(&s.device, &s.queue, *id, delta);
        }
    }

    pub(crate) fn free_egui_textures(&mut self, free: Vec<egui::TextureId>) {
        for id in free {
            self.hud.free_texture(&id);
        }
    }
}
