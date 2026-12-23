//! 选着色器包，以及随之而来的场景写法：线性亮度还是显示颜色，多重采样还是单采样。
use crate::stage::Mode;
use crate::voxel::pack::{Caps, ShaderPack};
use crate::voxel::{textures::TileSet, VoxelRenderer};
use crate::Renderer;

/// 这个包在当前设置下怎么写场景。最高档固定用线性亮度和单采样。
fn mode(caps: Caps, glow: bool) -> Mode {
    Mode {
        linear: caps.deferred || glow && caps.linear,
        single: caps.deferred,
    }
}

/// 景深虚哪些东西。对焦在画面中间。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DepthBlur {
    #[default]
    Off,
    /// 只虚焦点后面的，手边的东西始终清楚。玩的时候用。
    Background,
    /// 前后都虚，像相机。摆好机位拍照用：平视远处时，一格外的花草会糊成一片。
    Photo,
}

impl Renderer {
    /// Turns on the chunk renderer. `pack` selects the shader set; unusable
    /// packs fall back to the built-in baseline. Returns the pack in use.
    pub fn enable_voxels(&mut self, tiles: &TileSet, pack: &ShaderPack) -> Result<String, String> {
        let s = &self.screen;
        let wanted = mode(pack.caps(), self.glow);
        let output = self.stage.base_output(wanted);
        let mut v = VoxelRenderer::new(&s.device, &s.queue, output, s.mdi, tiles, pack)?;
        let kept = mode(v.caps(), self.glow);
        if kept != wanted {
            // 想用的档位不可用，退回了基础档：它只会直接输出显示颜色。
            v.set_output(&s.device, self.stage.base_output(kept))?;
        }
        let passes = &self.pipelines.layouts;
        self.stage.set_mode(&s.device, &s.queue, kept, passes)?;
        let origin = v.pack_origin.clone();
        v.rebase(self.origin);
        self.voxel = Some(v);
        // 网格的材质表记着旧贴图的层号，下次要用时重建。
        self.grid = None;
        self.stage.restart();
        Ok(origin)
    }

    /// 游戏中换着色器包，世界和贴图不重传。失败时返回原因，画面继续用原来那套。
    pub fn set_shader_pack(&mut self, pack: &ShaderPack) -> Result<(), String> {
        let s = &self.screen;
        if let Some(v) = &mut self.voxel {
            let wanted = mode(pack.caps(), self.glow);
            let old_mode = self.stage.mode();
            let old_pack = v.recipe().1;
            v.set_pack(&s.device, self.stage.base_output(wanted), pack)?;
            let passes = &self.pipelines.layouts;
            if let Err(e) = self.stage.set_mode(&s.device, &s.queue, wanted, passes) {
                let _ = v.set_pack(&s.device, self.stage.base_output(old_mode), &old_pack);
                return Err(e);
            }
            self.stage.restart();
        }
        Ok(())
    }

    /// 高档和最高档光影的光晕与自动曝光，默认关；其他档位和资源包自带的着色器不受影响。
    /// 高档会重编管线，画面停一下。失败时返回原因，继续用原来的。
    pub fn set_glow(&mut self, on: bool) -> Result<(), String> {
        if self.glow == on {
            return Ok(());
        }
        let s = &self.screen;
        if let Some(v) = &mut self.voxel {
            let (was, wanted) = (mode(v.caps(), self.glow), mode(v.caps(), on));
            if was != wanted {
                v.set_output(&s.device, self.stage.base_output(wanted))?;
                let passes = &self.pipelines.layouts;
                if let Err(e) = self.stage.set_mode(&s.device, &s.queue, wanted, passes) {
                    let _ = v.set_output(&s.device, self.stage.base_output(was));
                    return Err(e);
                }
            }
        }
        self.glow = on;
        Ok(())
    }

    /// 最高档的景深，见 [`DepthBlur`]。默认关，其他档位不受影响。
    pub fn set_depth_blur(&mut self, blur: DepthBlur) {
        self.depth_blur = blur;
    }
}
