//! 给运动通道补画区块渲染器里会动的部分。管线和第 0 组绑定由 [`crate::motion`] 设置。
use super::{batch, VoxelRenderer};
use wgpu::*;

impl VoxelRenderer {
    /// 掉落物与生物：本帧和上一帧的顶点各绑一路。
    pub(crate) fn draw_moved_models(&self, pass: &mut RenderPass<'_>) {
        self.dynamic.draw_moved(pass);
    }

    /// 不透明区块的形状，原点缓冲绑在第 1 组。
    pub(crate) fn draw_opaque_shapes(&self, pass: &mut RenderPass<'_>) {
        pass.set_bind_group(1, &self.groups[2], &[]);
        batch::record_plan(
            pass,
            &self.arena,
            &self.selection.opaque,
            self.opaque_args(),
        );
    }

    /// 半透明区块的形状，原点缓冲绑在第 1 组。
    pub(crate) fn draw_translucent_shapes(&self, pass: &mut RenderPass<'_>) {
        pass.set_bind_group(1, &self.groups[2], &[]);
        batch::record_plan(
            pass,
            &self.translucent_arena,
            &self.selection.translucent,
            self.indirect.as_ref().map(|args| args.translucent.buffer()),
        );
        self.record_clear_spaces(pass, 1);
    }

    /// 这一帧画完了：下一帧拿现在的动态模型和摆放当“上一帧”。
    pub(crate) fn finish_frame(&mut self) {
        self.dynamic.finish_frame();
        self.spaces.finish_frame();
        let cast = self.casting_movers();
        self.parts.finish_frame(cast);
    }
}
