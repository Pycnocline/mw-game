//! 区块渲染器里能单独拿出来看的中间画面，见 [`crate::peek`]。
use super::VoxelRenderer;
use crate::peek::{Peek, Show, Source};

impl VoxelRenderer {
    /// 这一档现有的，按一帧里产生的先后排列。各通道的含义见 `deferred.rs` 的 `LAYERS`。
    pub(crate) fn peeks(&self) -> Vec<Source<'_>> {
        let mut all = Vec::new();
        if let Some(shadow) = &self.shadow {
            let [near, far] = shadow.shown();
            all.push((Peek::ShadowNear, near, Show::Shadow));
            if shadow.has_far {
                all.push((Peek::ShadowFar, far, Show::Shadow));
            }
            if let Some(sheet) = shadow.clouds.sheet() {
                let linear = self.caps().deferred;
                let show = if linear { Show::Light } else { Show::Colour };
                all.push((Peek::Clouds, sheet, show));
            }
            if let Some(mirror) = shadow.clouds.mirror() {
                all.push((Peek::Mirror, &mirror.whole, Show::Light));
            }
        }
        if let Some(g) = &self.geometry {
            let [albedo, shape, light, material] = &g.layers;
            all.extend([
                (Peek::Albedo, albedo, Show::Colour),
                (Peek::Normal, shape, Show::Normal),
                (Peek::Occlusion, shape, Show::Channel(2)),
                (Peek::SkyLight, light, Show::Channel(0)),
                (Peek::BlockLight, light, Show::Channel(1)),
                (Peek::Glow, light, Show::Channel(2)),
                (Peek::Roughness, material, Show::Channel(0)),
                (Peek::Metal, material, Show::Channel(1)),
                (Peek::Wetness, material, Show::Channel(3)),
            ]);
        }
        all
    }
}
