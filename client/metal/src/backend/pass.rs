//! 场景渲染通道描述符构建与纹理拷贝辅助。
use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_metal::{
    MTLBlitCommandEncoder, MTLClearColor, MTLCommandBuffer, MTLCommandEncoder, MTLLoadAction,
    MTLRenderPassDescriptor, MTLStoreAction, MTLTexture,
};

use crate::targets::Targets;
use crate::types::UpscaleMode;

/// 按输出尺寸、缩放比例和超分模式计算实际内部绘制分辨率。
pub(crate) fn compute_render_size(
    output_size: [u32; 2],
    scale: f32,
    mode: UpscaleMode,
) -> [u32; 2] {
    let eff = if mode == UpscaleMode::Off { 1.0 } else { scale };
    [
        ((output_size[0] as f32 * eff).round() as u32).clamp(16, output_size[0].max(16)),
        ((output_size[1] as f32 * eff).round() as u32).clamp(16, output_size[1].max(16)),
    ]
}

/// 创建同时清理颜色、运动矢量和深度附件的场景渲染通道描述符。
pub(crate) fn make_scene_pass(targets: &Targets) -> Retained<MTLRenderPassDescriptor> {
    let pass = MTLRenderPassDescriptor::new();
    // SAFETY: 附件 0 (color) 和 1 (motion) 在有效下标范围内。
    unsafe {
        let c0 = pass.colorAttachments().objectAtIndexedSubscript(0);
        c0.setTexture(Some(&targets.scene_color));
        c0.setLoadAction(MTLLoadAction::Clear);
        c0.setStoreAction(MTLStoreAction::Store);
        c0.setClearColor(MTLClearColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 1.0,
        });

        let c1 = pass.colorAttachments().objectAtIndexedSubscript(1);
        c1.setTexture(Some(&targets.scene_motion));
        c1.setLoadAction(MTLLoadAction::Clear);
        c1.setStoreAction(MTLStoreAction::Store);
        c1.setClearColor(MTLClearColor {
            red: 0.0,
            green: 0.0,
            blue: 0.0,
            alpha: 0.0,
        });
    }
    let depth = pass.depthAttachment();
    depth.setTexture(Some(&targets.scene_depth));
    depth.setLoadAction(MTLLoadAction::Clear);
    depth.setStoreAction(MTLStoreAction::Store);
    depth.setClearDepth(1.0);
    pass
}

/// 在同一条命令缓冲内把 `src` 纹理完整拷贝至 `dst`（用于记录上一帧显示颜色）。
pub(crate) fn copy_texture(
    cmd: &ProtocolObject<dyn MTLCommandBuffer>,
    src: &ProtocolObject<dyn MTLTexture>,
    dst: &ProtocolObject<dyn MTLTexture>,
) -> Result<(), String> {
    let blit = cmd
        .blitCommandEncoder()
        .ok_or_else(|| "创建纹理拷贝 BlitCommandEncoder 失败".to_string())?;
    // SAFETY: 源与目标纹理尺寸和像素格式完全一致。
    unsafe {
        blit.copyFromTexture_toTexture(src, dst);
    }
    blit.endEncoding();
    Ok(())
}
