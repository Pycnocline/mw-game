//! 运行中换着色器包、输出格式和时域超分管线，以及这一帧用哪一套。
use super::surface_array::guarded;
use super::{pack, pipeline_set, VoxelRenderer};
use crate::pipeline::Output;
use pack::ShaderPack;
use wgpu::*;

impl VoxelRenderer {
    /// 换着色器包，区块网格和贴图都保留。先建好新的再替换；出错时返回原因，继续用原来的。
    /// 编译在当前线程进行，期间画面会停一下。
    pub(crate) fn set_pack(
        &mut self,
        device: &Device,
        output: Output,
        pack: &ShaderPack,
    ) -> Result<(), String> {
        let (built, shadow) = guarded(device, || {
            let built = self.layouts.build(device, pack, output);
            (built, self.layouts.shadow_map(device, &self.queue, pack))
        })?;
        let built = built?;
        self.load_surfaces(device, pack)?;
        self.pipelines = built;
        self.shadow = shadow;
        self.pack_origin = pack.origin.clone();
        self.pack = pack.clone();
        self.wide = None; // 时域超分那套还是旧包的，等重新编译。
        self.geometry = None;
        self.water.live = None;
        self.water.failed = false;
        self.clear = None;
        self.clear_failed = false;
        // 新的阴影图是空的，下一帧重画。
        self.casters.iter_mut().for_each(|c| c.cache.reset());
        Ok(())
    }

    /// 区块网格里的贴图槽位在纹理数组的哪一层。
    pub(crate) fn tile_layer(&self, slot: u16) -> u16 {
        self.layers.layer(slot)
    }

    /// 正在用的着色器档位；请求高档但不可用时会是基础档。
    pub fn tier(&self) -> pack::Tier {
        self.pack.tier
    }

    /// 打开渲染器时想用的着色器没能启用的原因，给客户端写日志和提示玩家。
    pub fn fallback(&self) -> Option<&str> {
        self.fallback.as_deref()
    }

    /// 这一帧的全局量和最高档的天空与主光，给叠在画面上的东西受光。
    pub(crate) fn light_buffers(&self) -> (&Buffer, &Buffer) {
        (&self.globals, self.heavens.block())
    }

    /// 正在用的包能用哪些功能。
    pub(crate) fn caps(&self) -> pack::Caps {
        self.pack.caps()
    }

    /// 换掉输出格式，着色器包不变。
    pub(crate) fn set_output(&mut self, device: &Device, output: Output) -> Result<(), String> {
        let pack = self.pack.clone();
        self.set_pack(device, output, &pack)
    }

    /// 后台编译新管线要用的布局和着色器包。
    pub(crate) fn recipe(&self) -> (pipeline_set::Layouts, ShaderPack) {
        (self.layouts.clone(), self.pack.clone())
    }

    /// 装上时域超分用的管线。区块网格、贴图和阴影图都保留。
    pub(crate) fn set_wide_pipelines(&mut self, set: pipeline_set::PipelineSet) {
        self.wide = Some(set);
    }

    /// 选定这一帧用的管线，在 `prepare` 之前调用。
    pub(crate) fn use_wide_pipelines(&mut self, on: bool) {
        self.use_wide = on && self.wide.is_some();
    }

    pub(super) fn active(&self) -> &pipeline_set::PipelineSet {
        match &self.wide {
            Some(wide) if self.use_wide => wide,
            _ => &self.pipelines,
        }
    }
}
